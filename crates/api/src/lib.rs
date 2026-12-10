//! API layer: turns HTTP requests into use-case calls and use-case results
//! into HTTP responses. `main.rs` only loads config and starts the server.

use axum::{Json, Router};
use tower_http::trace::TraceLayer;
use utoipa_scalar::{Scalar, Servable};

use crate::{config::HttpSettings, errors::ApiError, state::AppState};

pub mod config;
pub mod errors;
pub mod middleware;
pub mod openapi;
pub mod routes;
pub mod state;
pub mod telementry;

// Api json response
pub type ApiJsonResponse<T> = Result<Json<T>, ApiError>;

/// Build the whole HTTP app: API routes, docs, fallbacks and middleware.
pub fn app(state: AppState, http: &HttpSettings) -> Router {
    let (router, spec) = openapi::api_router().split_for_parts();

    let router = router
        .merge(Scalar::with_url("/doc", spec.clone()))
        .route(
            "/openapi.json",
            axum::routing::get(move || async move { axum::Json(spec) }),
        )
        .fallback(|| async { ApiError::NotFound })
        .method_not_allowed_fallback(|| async { ApiError::MethodNotAllowed })
        .layer(TraceLayer::new_for_http());

    middleware::apply(router, http)

    router.with_state(state)
}
