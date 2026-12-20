use axum::{Json, http::StatusCode, response::IntoResponse};
use domain::error::RepositoryError;
use serde::{Deserialize, Serialize};
use tracing::info;
use utoipa::ToSchema;

type BoxError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    BadRequest,
    UnprocessableEntity,
    Unavailable,
    NotFound,
    MethodNotAllowed,
    Internal,
    Timeout,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FieldError {
    pub field_name: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ErrorResponse {
    pub code: ErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<FieldError>>,
}

#[derive(Debug, thiserror::Error, Default)]
pub enum ApiError {
    #[default]
    #[error("bad request")]
    BadRequest,
    #[error("unprocessable entity")]
    UnprocessableEntity,
    #[error("resource not found")]
    NotFound,
    #[error("method not allowed")]
    MethodNotAllowed,
    #[error("timeout")]
    Timeout,
    #[error("something wrong happened")]
    Internal(#[from] BoxError),
    #[error("malformed fields")]
    Field(Option<Vec<FieldError>>),
    #[error("database unavailable")]
    Unavailable(#[source] BoxError),
}

type ErrorParts = (StatusCode, ErrorCode, String, Option<Vec<FieldError>>);

impl ApiError {
    pub fn to_error_parts(&self) -> ErrorParts {
        info!(err=?self.to_string());
        
        match self {
            ApiError::BadRequest => (
                StatusCode::BAD_REQUEST,
                ErrorCode::BadRequest,
                self.to_string(),
                None,
            ),
            ApiError::Field(fields) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                ErrorCode::UnprocessableEntity,
                self.to_string(),
                fields.clone(),
            ),
            ApiError::Internal(why) => {
                info!(err=?why);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    ErrorCode::Internal,
                    self.to_string(),
                    None,
                )
            }
            ApiError::Unavailable(why) => {
                info!(err=?why);
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    ErrorCode::Unavailable,
                    self.to_string(),
                    None,
                )
            }
            ApiError::MethodNotAllowed => (
                StatusCode::METHOD_NOT_ALLOWED,
                ErrorCode::MethodNotAllowed,
                self.to_string(),
                None,
            ),
            ApiError::NotFound => (
                StatusCode::NOT_FOUND,
                ErrorCode::NotFound,
                self.to_string(),
                None,
            ),
            ApiError::UnprocessableEntity => (
                StatusCode::UNPROCESSABLE_ENTITY,
                ErrorCode::UnprocessableEntity,
                self.to_string(),
                None,
            ),
            ApiError::Timeout => (
                StatusCode::REQUEST_TIMEOUT,
                ErrorCode::Timeout,
                self.to_string(),
                None,
            ),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        let parts = self.to_error_parts();

        let body = ErrorResponse {
            code: parts.1,
            message: parts.2,
            fields: parts.3,
        };

        (parts.0, Json(body)).into_response()
    }
}

impl From<RepositoryError> for ApiError {
    fn from(err: RepositoryError) -> Self {
        match err {
            RepositoryError::Unavailable(..) => Self::Unavailable(err.into()),
            RepositoryError::Unexpected(..) => Self::Internal(err.into()),
        }
    }
}
