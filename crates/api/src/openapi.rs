use crate::{errors::ErrorResponse, routes::health::__path_healthz};
use utoipa::OpenApi;

// `ErrorResponse` is listed because utoipa doesn't add the schemas that
// `CommonErrors` uses; without it, their references could point at nothing.
#[derive(Debug, OpenApi)]
#[openapi(paths(healthz), components(schemas(ErrorResponse)))]
pub struct ApiDoc;
