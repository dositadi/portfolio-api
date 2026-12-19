use crate::routes::health::__path_healthz;
use utoipa::OpenApi;

#[derive(Debug, OpenApi)]
#[openapi(paths(healthz))]
pub struct ApiDoc;
