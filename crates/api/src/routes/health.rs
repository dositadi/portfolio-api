use axum::{Json, http::StatusCode};
use serde::Serialize;

use crate::errors::ApiError;

#[derive(Debug, Serialize)]
pub struct Health {
    code: String,
    message: &'static str,
}

pub async fn healthz() -> Result<Json<Health>, ApiError> {
    Ok(Json(Health {
        code: StatusCode::OK.to_string(),
        message: "server is healthy",
    }))
}
