//! API layer: turns HTTP requests into use-case calls and use-case results
//! into HTTP responses. `main.rs` only loads config and starts the server.

use axum::{Json, Router};
use tower_http::trace::TraceLayer;
use utoipa_scalar::{Scalar, Servable};

use crate::{errors::ApiError, middleware::RateLimitSettings, state::AppState};

pub mod config;
pub mod errors;
pub mod middleware;
pub mod openapi;
pub mod routes;
pub mod state;
pub mod telementry;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HttpSettings {
    /// A request still running after this many seconds gets 503 `timeout`.
    pub request_timeout_secs: Duration,
    /// Larger request bodies get 413 `payload_too_large`.
    pub body_limits_bytes: usize,
    pub rate_limiting: RateLimitSettings,
}

impl HttpSettings {
    #[must_use]
    pub fn request_timeout(&self) -> Duration {
        self.request_timeout_secs
    }
}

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

    let router = middleware::apply(router, &http.rate_limiting);

    router.with_state(state)
}
