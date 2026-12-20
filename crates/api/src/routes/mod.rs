use axum::{
    Router,
    http::{HeaderValue, header},
    middleware::from_fn,
};
use tower::ServiceBuilder;
use tower_http::set_header::SetResponseHeaderLayer;

pub mod health;
pub mod routes;

use crate::{
    HttpSettings,
    errors::ApiError,
    middleware::{apply, handle_axum_default_response, log_request_and_response, request_id},
    routes::routes::Route,
    state::AppState,
};

pub async fn app(state: AppState, routes: Vec<Route>, settings: HttpSettings) -> Router {
    let router = set_up_router(routes).await;

    let router = protect_route(router.clone());

    apply(router, &settings)
        .await
        .layer(from_fn(handle_axum_default_response))
        .layer(from_fn(log_request_and_response))
        .layer(from_fn(request_id))
        .with_state(state) // Always put with state last
}

pub async fn set_up_router(routes: Vec<Route>) -> Router<AppState> {
    let mut router = Router::new();

    for route in routes {
        let handler = route.method;

        router = router.route(route.path, handler);
    }

    router
        .method_not_allowed_fallback(|| async { ApiError::MethodNotAllowed })
        .fallback(|| async { ApiError::NotFound })
}

pub fn protect_route(router: Router<AppState>) -> Router<AppState> {
    let service = ServiceBuilder::new()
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
