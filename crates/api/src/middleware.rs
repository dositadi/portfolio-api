//! Limits every request goes through: rate limit, body size, timeout.
//! Each one answers with the shared JSON error body, like the handlers do.

use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use axum::{
    BoxError, Router,
    error_handling::HandleErrorLayer,
    extract::{ConnectInfo, Request},
    http::{HeaderMap, StatusCode, header},
    middleware::map_response,
    response::{IntoResponse, Response},
};
use tower::ServiceBuilder;
use tower_governor::{
    GovernorError, GovernorLayer, governor::GovernorConfigBuilder, key_extractor::KeyExtractor,
};
use tower_http::limit::RequestBodyLimitLayer;

use crate::{errors::ApiError, lib::HttpSettings};

/// Token bucket per client IP: a client may send `burst` requests at once,
/// then one more each `period_ms`. Over the limit → 429 `rate_limited`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitSettings {
    pub period_ms: Duration,
    pub burst: NonZeroU32,
    /// Where the client's IP comes from. Only use a header behind a proxy that sets it.
    pub client_ip_source: ClientIpSource,
}

impl Default for RateLimitSettings {
    fn default() -> Self {
        Self {
            burst: NonZeroU32::new(5).expect("burst is positive"),
            period_ms: Duration::from_millis(1000),
            client_ip_source: ClientIpSource::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")] // `APP_HTTP__RATE_LIMIT__CLIENT_IP_SOURCE=x_forwarded_for`
pub enum ClientIpSource {
    /// The TCP peer address. Right when clients connect directly (local dev).
    #[default]
    Peer,
    /// The **last** `X-Forwarded-For` entry: the address our own proxy (Render) saw.
    /// Earlier entries are whatever the client sent, so they're ignored.
    XForwardFor,
    /// `CF-Connecting-IP`, set by Cloudflare. Only safe if the origin accepts
    /// traffic from Cloudflare alone; otherwise anyone can fake it.
    CfConnectingIp,
}

/// Wrap `router` in the request limits. In Axum the layer added last runs first,
/// so a request meets them in this order: rate limit → body limit → timeout → handler.
pub fn apply<S>(router: Router<S>, settings: &RateLimitSettings) -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    // Per-IP token bucket: `burst` requests at once, then one more every `period_ms`.
    let rate_limit = Arc::new(
        GovernorConfigBuilder::default()
            .key_extractor(ClientIp(settings.client_ip_source))
            .period(settings.period_ms)
            .burst_size(settings.burst.get())
            .finish()
            .expect("period and burst are non zero, so the config is valid"),
    );

    // The limiter keeps one entry per IP it has seen; regularly drop the ones whose
    // bucket is full again (they hold no information). A weak reference, so this
    // stops once the app (and its limiter) is dropped.
    let limiter = Arc::downgrade(rate_limit.limiter());
    every_minute(move || limiter.upgrade().map(|l| l.retain_recent()).is_some());

    router
        .layer(
            ServiceBuilder::new()
                // The timeout layer fails with an error instead of a response;
                // `HandleErrorLayer` turns that error into our JSON 503.
                .layer(HandleErrorLayer::new(timeout_error))
                .timeout(settings.request_timeout()),
        )
        .layer(RequestBodyLimitLayer::new(settings.body_limits_bytes))
        .layer(map_response(json_payload_too_large))
        .layer(GovernorLayer::new(rate_limit).error_handler(rate_limit_error))
}

fn rate_limit_error(err: GovernorError) -> Response {
    match err {
        GovernorError::TooManyRequests { wait_time, .. } => ApiError::RateLimited {
            retry_after_secs: wait_time.max(1),
        }
        .into_response(),
        GovernorError::UnableToExtractKey => {
            ApiError::Internal("rate limiter could not find the client IP".into()).into_response()
        }
        GovernorError::Other { code, msg, .. } => {
            ApiError::Internal(format!("rate limiter error {code}: {msg:?}").into()).into_response()
        }
    }
}

async fn json_payload_too_large(response: Response) -> Response {
    let is_json = response
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v.as_bytes().starts_with(b"application/json"));

    if response.status() == StatusCode::PAYLOAD_TOO_LARGE && !is_json {
        ApiError::PayloadTooLarge.into_response()
    } else {
        response
    }
}

async fn timeout_error(err: BoxError) -> ApiError {
    tracing::warn!(error = %err, "request timed out");

    ApiError::Timeout
}

/// Run `job` once a minute in the background until it returns `false`.
/// Skipped outside a Tokio runtime (nothing to run it on).
fn every_minute(mut job: impl FnMut() -> bool + Send + 'static) {
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return;
    };

    runtime.spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(60));

        tick.tick().await;

        loop {
            tick.tick().await;
            if !job() {
                break;
            }
        }
    });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientIp(pub ClientIpSource);

impl KeyExtractor for ClientIp {
    type Key = IpAddr;

    fn extract<T>(
        &self,
        req: &axum::http::Request<T>,
    ) -> Result<Self::Key, tower_governor::GovernorError> {
        let ip = match self.0 {
            ClientIpSource::Peer => peer_ip(req),
            ClientIpSource::XForwardFor => last_forwarded_for(req.headers()),
            ClientIpSource::CfConnectingIp => cf_connecting_ip(req.headers()),
        };

        ip.ok_or(GovernorError::UnableToExtractKey)
    }
}

fn cf_connecting_ip(headers: &HeaderMap) -> Option<IpAddr> {
    headers
        .get("cf-connecting-ip")?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Last entry of `X-Forwarded-For` (`client, proxy1, proxy2`): the one our proxy appended.
fn last_forwarded_for(headers: &HeaderMap) -> Option<IpAddr> {
    headers
        .get_all("x-forwarded-for")
        .iter()
        .next_back()?
        .to_str()
        .ok()?
        .rsplit(',')
        .next()?
        .trim()
        .parse()
        .ok()
}

fn peer_ip<T>(req: &Request<T>) -> Option<IpAddr> {
    req.extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| addr.ip())
}
