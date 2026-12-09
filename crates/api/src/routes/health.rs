use axum::extract::State;
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{ApiJsonResponse, errors::ErrorBody, state::AppState};

/// Routes for this module. `routes!` registers the handler and its spec entry together.
pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(health))
}

/// Body of a healthy response.
#[derive(Debug, Serialize, ToSchema)]
pub struct HealthResponse {
    /// Always `"ok"` on a 200.
    #[schema(example = "ok")]
    pub status: &'static str,
    /// When the database stored this heartbeat (RFC 3339, UTC).
    #[serde(with = "time::serde::rfc3339")] // serialize as "2026-12-02T12:00:00Z"
    #[schema(value_type = String, format = DateTime)] // tell utoipa it's a date-time string
    pub db_time: OffsetDateTime,
}


/// Check the service and database.
#[utoipa::path(
    get,
    path = "/healthz",
    tag = "system",
    operation_id = "getHealth",
    summary = "Check service and database health",
    description = "Writes a heartbeat row and returns the database time. \
        A 200 proves the API and the database both work. Each call is a real \
        database write, which also keeps the free Supabase project from pausing. \
        No authentication. Safe to call every few minutes from an uptime monitor. \
        Rate limited per client IP like every endpoint (default: bursts of 10, \
        then 1 request per second).",
    responses(
        (status = 200, description = "Service and database are healthy.", body = HealthResponse),
        (status = 413, description = "Request body over the size limit (default 1 MiB). Error code: `payload_too_large`.", body = ErrorBody),
        (status = 429, description = "Too many requests from this client IP. Error code: `rate_limited`.", body = ErrorBody,
            headers(("Retry-After" = u64, description = "Seconds to wait before retrying."))),
        (status = 500, description = "Unexpected failure. Error code: `internal`.", body = ErrorBody),
        (status = 503, description = "The database can't be reached (error code `db_unavailable`), \
            or the request took longer than the server's time limit, default 10 s (error code `timeout`). \
            Safe to retry.", body = ErrorBody),
    ),
)]
pub async fn health(State(state): State<AppState>) -> ApiJsonResponse<HealthResponse> {
    let beat = state.health.check().await?;

    Ok(axum::Json(HealthResponse {
        db_time: beat.beat_at,
        status: "ok",
    }))
}
