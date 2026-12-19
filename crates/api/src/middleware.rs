use axum::{
    Router,
    body::Body,
    extract::Request,
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
};
use tower::ServiceBuilder;
use tower_http::timeout::TimeoutLayer;

use crate::{HttpSettings, errors::ApiError, state::AppState};

pub async fn apply(router: Router<AppState>, settings: &HttpSettings) -> Router<AppState> {
    let services: ServiceBuilder<
        tower::layer::util::Stack<TimeoutLayer, tower::layer::util::Identity>,
    > = ServiceBuilder::new().layer(TimeoutLayer::with_status_code(
        StatusCode::REQUEST_TIMEOUT,
        settings.request_timeout,
    ));

    router.layer(services)
}

pub async fn handle_axum_default_response(req: Request, next: Next) -> Response<Body> {
    let res = next.run(req).await;

    if res.status() == StatusCode::REQUEST_TIMEOUT {
        return ApiError::Timeout.into_response();
    }

    res
}
