//! OpenAPI document. Paths come from the `#[utoipa::path]` on each handler,
//! collected by `OpenApiRouter`, so the router and the spec can't drift apart.

use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;

use crate::{routes, state::AppState};

#[derive(OpenApi)]
#[openapi(
    info (
        title = "Portfolio API",
        description = "Backend for the portfolio site: projects, blog posts, CV and contact form."
    ),
    tags (
        (
            name = "system",
            description = "Service health and operations."
        ),
    ),
    components (schemas(crate::errors::ErrorBody,
    crate::errors::ErrorCode))
)]
struct ApiDoc;

pub fn api_router() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(ApiDoc::openapi()).merge(routes::health::router())
}
