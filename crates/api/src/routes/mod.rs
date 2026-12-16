use axum::{
    Router,
    http::{HeaderValue, StatusCode, header},
};
use tower::ServiceBuilder;
use tower_http::{set_header::SetResponseHeaderLayer, timeout::TimeoutLayer};

pub mod health;
pub mod routes;

use crate::{HttpSettings, errors::ApiError, routes::routes::Route, state::AppState};

pub fn set_up_router(state: AppState, routes: Vec<Route>) -> Router<AppState> {
    let mut router = Router::new();

    for route in routes {
        let handler = route.method;

        router = router.route(route.path, handler);
    }

    let router = router
        .method_not_allowed_fallback(|| async { ApiError::MethodNotAllowed })
        .fallback(|| async { ApiError::NotFound })
        .with_state(state);

    protect_route(router)
}

pub fn protect_route(router: Router<AppState>) -> Router<AppState> {
    let service = ServiceBuilder::new()
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/json"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_XSS_PROTECTION,
            HeaderValue::from_static("0"),
        ));

    router.layer(service)
}

pub fn apply(router: Router<AppState>, settings: HttpSettings) -> Router<AppState> {
    let service = ServiceBuilder::new().layer(TimeoutLayer::with_status_code(
        StatusCode::REQUEST_TIMEOUT,
        settings.request_timeout,
    ));

    //add more

    router.layer(service)
}
