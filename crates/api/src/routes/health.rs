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
        No authentication. Safe to call every few minutes from an uptime monitor.",
    responses(
        (status = 200, description = "Service and database are healthy.", body = HealthResponse),
        (status = 503, description = "The database can't be reached. Error code: `db_unavailable`.", body = ErrorBody),
        (status = 500, description = "Unexpected failure. Error code: `internal`.", body = ErrorBody),
    ),
)]
pub async fn health(State(state): State<AppState>) -> ApiJsonResponse<HealthResponse> {
    let beat = state.health.check().await?;

    Ok(axum::Json(HealthResponse {
        db_time: beat.beat_at,
        status: "ok",
    }))
}
