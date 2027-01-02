use std::sync::Arc;

use axum::{
    Json, Router,
    http::{HeaderValue, header},
    middleware::from_fn,
    routing::MethodRouter,
};
use tower::ServiceBuilder;
use tower_http::set_header::SetResponseHeaderLayer;
use utoipa::OpenApi;
use utoipa_scalar::{Scalar, Servable};

pub mod health;
pub mod routes;

use crate::{
    HttpSettings,
    errors::ApiError,
    middleware::{
        ClientRateLimiter, apply, handle_axum_default_response, log_request_and_response,
        request_id,
    },
    openapi::{self, ApiDoc},
    routes::routes::Route,
    state::AppState,
};

pub fn app(
    state: AppState,
    routes: Vec<Route>,
    settings: HttpSettings,
    limiter: Arc<ClientRateLimiter>,
) -> Router {
    let router = set_up_router(routes);

    let openapi = openapi::ApiDoc::openapi();

    let router = apply(router, &settings, limiter)
        .route(
            "/openapi.json",
            MethodRouter::new().get(|| async { Json(ApiDoc::openapi()) }),
        )
        .merge(Scalar::with_url("/docs", openapi))
        .layer(from_fn(handle_axum_default_response));

    // Outside `handle_axum_default_response`, which builds new responses and
    // would drop headers set before it.
    protect_route(router)
        .layer(from_fn(log_request_and_response))
        .layer(from_fn(request_id))
        .with_state(state) // Always put with state last
}

pub fn set_up_router(routes: Vec<Route>) -> Router<AppState> {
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
