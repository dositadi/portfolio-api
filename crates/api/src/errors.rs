//! The API's error type and the shared JSON error body.
//!
//! Every error response has the same shape:
//! `{"error": {"code": "db_unavailable", "message": "..."}}`

use axum::{
    BoxError, Json,
    http::{StatusCode, header},
    response::IntoResponse,
};
use domain::error::RepositoryError;
use serde::Serialize;
use utoipa::ToSchema;

/// Stable machine-readable codes. Clients switch on these, so renaming one is a breaking change.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")] // `DbUnavailable` -- "db_unavailable"
pub enum ErrorCode {
    NotFound,
    MethodNotAllowed,
    PayloadTooLarge,
    RateLimited,
    DbUnavailable,
    Timeout,
    Internal,
}

/// Shared error body (documented once in the spec, reused by every endpoint).
#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorBody {
    pub error: ErrorDetail,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ErrorDetail {
    pub code: ErrorCode,
    pub message: String,
}

/// Every way a handler can fail. Handlers return `Result<T, ApiError>`.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("not found")]
    NotFound,
    #[error("method not allowed")]
    MethodNotAllowed,
    #[error("request body too large")]
    PayloadTooLarge,
    #[error("rate limited; retry after {retry_after_secs}s")]
    RateLimited { retry_after_secs: u64 },
    #[error("database unavailable")]
    DbUnavailable(#[source] RepositoryError),
    #[error("request timed out")]
    Timeout,
    #[error("internal error")]
    /// Boxed so any unexpected error fits; only logged, never shown to the client.
    Internal(#[source] BoxError),
}

/// `?` on a `RepositoryError` inside a handler converts it with this.
impl From<RepositoryError> for ApiError {
    fn from(err: RepositoryError) -> Self {
        match err {
            RepositoryError::Unavailable(_) => Self::DbUnavailable(err),
            RepositoryError::Unexpected(_) => Self::Internal(Box::new(err)),
        }
    }
}

impl ApiError {
    /// HTTP status, error code and client-safe message for each variant.
    fn parts(&self) -> (StatusCode, ErrorCode, &'static str) {
        match self {
            ApiError::DbUnavailable(_) => (
                StatusCode::SERVICE_UNAVAILABLE,
                ErrorCode::DbUnavailable,
                "database is unavailable. Try again shortly",
            ),
            ApiError::Internal(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorCode::Internal,
                "something went wrong",
            ),
            ApiError::MethodNotAllowed => (
                StatusCode::METHOD_NOT_ALLOWED,
                ErrorCode::MethodNotAllowed,
                "method not allowed on this part",
            ),
            ApiError::PayloadTooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                ErrorCode::PayloadTooLarge,
                "The request body is too large",
            ),
            ApiError::RateLimited { .. } => (
                StatusCode::TOO_MANY_REQUESTS,
                ErrorCode::RateLimited,
                "Too many requests. Wait for the time in the Retry-After header.",
            ),
            ApiError::NotFound => (
                StatusCode::NOT_FOUND,
                ErrorCode::NotFound,
                "Resource not found",
            ),
            Self::Timeout => (
                StatusCode::REQUEST_TIMEOUT,
                ErrorCode::NotFound,
                "The request took too long. Try again shortly",
            ),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        let (status_code, code, message) = self.parts();

        let body = ErrorBody {
            error: ErrorDetail {
                code,
                message: message.into(),
            },
        };

        let mut response = (status_code, Json(body)).into_response();

        if let Self::RateLimited { retry_after_secs } = self {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, retry_after_secs.into());
        }
        response
    }
}
