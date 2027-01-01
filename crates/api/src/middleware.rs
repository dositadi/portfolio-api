use std::any::Any;

use axum::{
    Router,
    body::Body,
    extract::{DefaultBodyLimit, Request},
    http::{HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use tower::ServiceBuilder;
use tower_http::{catch_panic::CatchPanicLayer, timeout::TimeoutLayer};
use tracing::info;
use uuid::Uuid;

use crate::{HttpSettings, errors::ApiError, extract, state::AppState};
#[derive(Debug, Clone)]
pub struct RequestId(pub Uuid);

pub fn apply(router: Router<AppState>, settings: &HttpSettings) -> Router<AppState> {
    let services: ServiceBuilder<
        tower::layer::util::Stack<TimeoutLayer, tower::layer::util::Identity>,
    > = ServiceBuilder::new().layer(TimeoutLayer::with_status_code(
        StatusCode::REQUEST_TIMEOUT,
        settings.request_timeout,
    ));

    router
        .layer(DefaultBodyLimit::max(extract::MAX_BODY_SIZE))
        .layer(CatchPanicLayer::custom(handle_panic))
        .layer(services)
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
        return ApiError::PayloadTooLarge(extract::MAX_BODY_SIZE).into_response();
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
