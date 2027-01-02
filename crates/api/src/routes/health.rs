use axum::{Json, extract::State, http::StatusCode};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::{ToSchema};

use crate::{
    errors::{ApiError, ErrorResponse},
    state::AppState,
};

#[derive(Debug, Serialize, ToSchema)]
pub struct Health {
    code: String,
    message: &'static str,
    #[serde(with = "time::serde::rfc3339")]
    beat_at: OffsetDateTime,
}

#[utoipa::path(
    get, path = "/healthz", tag = "healthz", operation_id = "getHealth",
    summary = "Database health", description = "Writes to and returns the database last beat time",
    responses(
        (status = 200, description = "Database Healthy", body = Health),
        (status = 408, description = "Request timed out.", body = ErrorResponse),
        (status = 429, description = "Too many requests from this IP. Wait `Retry-After` seconds.", body = ErrorResponse,
            headers(("Retry-After" = u64, description = "Seconds to wait, at least 1"))),
        (status = 500, description = "Something wrong happened.", body = ErrorResponse),
        (status = 503, description = "Database Unavailable Code: `down`.", body = ErrorResponse),
    )
)]
pub async fn healthz(State(state): State<AppState>) -> Result<Json<Health>, ApiError> {
    let heart_beat = state.postgres.check().await?;

    Ok(Json(Health {
        beat_at: heart_beat.beat_at,
        code: StatusCode::OK.as_str().to_owned(),
        message: "database is healthy",
    }))
}

