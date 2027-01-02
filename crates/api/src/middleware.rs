use std::{any::Any, sync::Arc, time::Duration};

use application::ratelimiter::RateLimiter;
use axum::{
    Router,
    body::Body,
    extract::{DefaultBodyLimit, Request},
    http::{HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use governor::middleware::StateInformationMiddleware;
use infrastructure::ratelimiter::RateLimit;
use tower::ServiceBuilder;
use tower_http::{catch_panic::CatchPanicLayer, timeout::TimeoutLayer};
use tower_governor::{GovernorError, GovernorLayer, governor::GovernorConfig};
use tracing::info;
use uuid::Uuid;

use crate::{HttpSettings, errors::ApiError, rate_limit_keys::Ip, state::AppState};

#[derive(Debug, Clone)]
pub struct RequestId(pub Uuid);

/// The limiter for the whole API: one allowance per client IP.
pub type ClientRateLimiter = GovernorConfig<Ip, StateInformationMiddleware>;

/// Build the limiter. Separate from [`apply`] so bad limits stop startup, and
/// so `main` can share it with [`forget_idle_clients`].
pub fn client_rate_limiter(settings: &HttpSettings) -> anyhow::Result<Arc<ClientRateLimiter>> {
    let limit = RateLimit::new(settings.rate_limit, Ip::new(settings.ip_source.clone()))?;

    Ok(Arc::new(limit.rate_limit_builder()?))
}

/// The limiter keeps an entry for every IP it has seen. Drop the ones whose
/// allowance is full again, or memory grows with every new client. Never returns.
pub async fn forget_idle_clients(limiter: Arc<ClientRateLimiter>, every: Duration) {
    let mut ticks = tokio::time::interval(every);

    loop {
        ticks.tick().await;
        limiter.limiter().retain_recent();
    }
}

pub fn apply(
    router: Router<AppState>,
    settings: &HttpSettings,
    limiter: Arc<ClientRateLimiter>,
) -> Router<AppState> {
    let services: ServiceBuilder<
        tower::layer::util::Stack<TimeoutLayer, tower::layer::util::Identity>,
    > = ServiceBuilder::new().layer(TimeoutLayer::with_status_code(
        StatusCode::REQUEST_TIMEOUT,
        settings.request_timeout,
    ));

    router
        .layer(DefaultBodyLimit::max(settings.body_limit))
        .layer(CatchPanicLayer::custom(handle_panic))
        .layer(services)
        // Last, so it runs first: a blocked request does no other work.
        .layer(GovernorLayer::new(limiter).error_handler(handle_rate_limit_error))
}

fn handle_rate_limit_error(err: GovernorError) -> Response<Body> {
    match err {
        GovernorError::TooManyRequests { wait_time, headers } => {
            // `wait_time` is rounded down, so waiting that long can be too short.
            let mut response = ApiError::RateLimited(wait_time + 1).into_response();

            // Keep `x-ratelimit-limit` and `-remaining`; these two hold the short time.
            if let Some(mut headers) = headers {
                headers.remove(header::RETRY_AFTER);
                headers.remove("x-ratelimit-after");
                response.headers_mut().extend(headers);
            }

            response
        }
        // Our mistake, not the client's: `CLIENT_IP_SOURCE` doesn't match the setup.
        err => ApiError::Internal(format!("rate limiter: {err} Check CLIENT_IP_SOURCE").into())
            .into_response(),
    }
}

fn handle_panic(panic: Box<dyn Any + Send + 'static>) -> Response<Body> {
    let reason = panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic.downcast_ref::<&str>().map(ToString::to_string))
        .unwrap_or_else(|| "unknown panic".to_owned());

    ApiError::Internal(format!("handler panicked: {reason}").into()).into_response()
}

pub async fn handle_axum_default_response(req: Request, next: Next) -> Response<Body> {
    let res = next.run(req).await;

    if res.status().eq(&StatusCode::REQUEST_TIMEOUT) {
        return ApiError::Timeout.into_response();
    } else if res.status().eq(&StatusCode::PAYLOAD_TOO_LARGE) {
        return ApiError::PayloadTooLarge.into_response();
    }

    res
}

pub async fn request_id(mut req: Request, next: Next) -> Response<Body> {
    let req_id = uuid::Uuid::new_v4();

    req.extensions_mut().insert(RequestId(req_id));

    let mut resp = next.run(req).await;

    if let Ok(value) = HeaderValue::from_str(&req_id.to_string()) {
        resp.headers_mut().insert("X-Request-Id", value);
    }

    resp
}

pub async fn log_request_and_response(req: Request, next: Next) -> Response<Body> {
    let req_id = req
        .extensions()
        .get::<RequestId>()
        .cloned()
        .unwrap_or(RequestId(Uuid::nil()))
        .0
        .to_string();

    let path = req.uri().clone();
    let version = req.version();

    info!(
        path = %path,
        version = ?version,
        request_id = %req_id,
        "incoming request",
    );

    let res = next.run(req).await;

    info!(path = ?path, version = ?version, request_id = ?req_id, status = ?res.status(),"outgoing response",);

    res
}
