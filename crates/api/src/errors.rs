use axum::{
    Json,
    http::{StatusCode, header},
    response::IntoResponse,
};
use domain::error::RepositoryError;
use serde::{Deserialize, Serialize};
use tracing::info;
use utoipa::{IntoResponses, ToSchema};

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
    PayloadTooLarge,
    RateLimited,
    UnsupportedMediaType,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FieldError {
    pub field_name: String,
    pub messages: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ErrorResponse {
    pub code: ErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<FieldError>>,
}

/// The errors any endpoint can return, because the middleware around every
/// route makes them. Only for the spec: list it in `responses(...)`, next to
/// the endpoint's own statuses. Handlers still return [`ApiError`].
#[derive(Debug, IntoResponses)]
pub enum CommonErrors {
    #[response(status = 408, description = "Request timed out.")]
    Timeout(ErrorResponse),

    #[response(
        status = 429,
        description = "Too many requests from this IP. Wait `Retry-After` seconds.",
        headers(("Retry-After" = u64, description = "Seconds to wait, at least 1"))
    )]
    RateLimited(ErrorResponse),

    #[response(status = 500, description = "Something wrong happened.")]
    Internal(ErrorResponse),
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
    #[error("payload too large")]
    PayloadTooLarge,
    #[error("unsupported media type")]
    UnsupportedMediaType,
    #[error("rate limit exceeded. try again in {0}s")]
    RateLimited(u64),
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
            ApiError::PayloadTooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                ErrorCode::PayloadTooLarge,
                self.to_string(),
                None,
            ),
            ApiError::RateLimited(_) => (
                StatusCode::TOO_MANY_REQUESTS,
                ErrorCode::RateLimited,
                self.to_string(),
                None,
            ),
            ApiError::UnsupportedMediaType => (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                ErrorCode::UnsupportedMediaType,
                self.to_string(),
                None,
            ),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        let parts = self.to_error_parts();
        let retry_after = match &self {
            ApiError::RateLimited(seconds) => Some([(header::RETRY_AFTER, seconds.to_string())]),
            _ => None,
        };

        let body = ErrorResponse {
            code: parts.1,
            message: parts.2,
            fields: parts.3,
        };

        (parts.0, retry_after, Json(body)).into_response()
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

impl From<validator::ValidationErrors> for ApiError {
    fn from(value: validator::ValidationErrors) -> Self {
        let mut errors = Vec::new();

        for (field, field_errors) in value.field_errors().into_iter() {
            let messages = field_errors
                .iter()
                .map(|err| {
                    err.message
                        .as_ref()
                        .map(|m| m.to_string())
                        .unwrap_or_else(|| format!("invalid value for {}; ({})", field, err.code))
                })
                .collect::<Vec<String>>();

            errors.push(FieldError {
                field_name: field.to_string(),
                messages,
            });
        }

        if errors.len() > 0 {
            return ApiError::Field(Some(errors));
        }

        ApiError::Field(None)
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use axum::body::to_bytes;
    use serde_json::{Value, json};

    use super::*;

    fn boxed(msg: &str) -> BoxError {
        io::Error::other(msg.to_owned()).into()
    }

    #[test]
    fn each_error_has_its_status_and_code() {
        let cases = [
            (
                ApiError::BadRequest,
                StatusCode::BAD_REQUEST,
                ErrorCode::BadRequest,
            ),
            (
                ApiError::UnprocessableEntity,
                StatusCode::UNPROCESSABLE_ENTITY,
                ErrorCode::UnprocessableEntity,
            ),
            (
                ApiError::Field(None),
                StatusCode::UNPROCESSABLE_ENTITY,
                ErrorCode::UnprocessableEntity,
            ),
            (
                ApiError::NotFound,
                StatusCode::NOT_FOUND,
                ErrorCode::NotFound,
            ),
            (
                ApiError::MethodNotAllowed,
                StatusCode::METHOD_NOT_ALLOWED,
                ErrorCode::MethodNotAllowed,
            ),
            (
                ApiError::Timeout,
                StatusCode::REQUEST_TIMEOUT,
                ErrorCode::Timeout,
            ),
            (
                ApiError::Internal(boxed("x")),
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorCode::Internal,
            ),
            (
                ApiError::Unavailable(boxed("x")),
                StatusCode::SERVICE_UNAVAILABLE,
                ErrorCode::Unavailable,
            ),
        ];

        for (err, status, code) in cases {
            let (got_status, got_code, _, _) = err.to_error_parts();
            assert_eq!((got_status, got_code), (status, code), "for {err:?}");
        }
    }

    #[test]
    fn internal_details_never_reach_the_message() {
        let err = ApiError::Internal(boxed("password=hunter2 at db.internal"));

        let (_, _, message, _) = err.to_error_parts();

        assert_eq!(message, "something wrong happened");
    }

    #[test]
    fn repository_errors_map_to_api_errors() {
        let down = ApiError::from(RepositoryError::Unavailable(boxed("refused")));
        let broken = ApiError::from(RepositoryError::Unexpected(boxed("bad row")));

        assert!(matches!(down, ApiError::Unavailable(_)), "got {down:?}");
        assert!(matches!(broken, ApiError::Internal(_)), "got {broken:?}");
    }

    async fn body_of(err: ApiError) -> (StatusCode, Value) {
        let response = err.into_response();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("read body");
        (status, serde_json::from_slice(&bytes).expect("JSON body"))
    }

    #[tokio::test]
    async fn response_body_is_code_and_message_without_empty_fields() {
        let (status, body) = body_of(ApiError::NotFound).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(
            body,
            json!({"code": "not_found", "message": "resource not found"})
        );
    }

    #[tokio::test]
    async fn field_errors_are_listed_in_the_body() {
        let mut messages = Vec::new();
        messages.push("not an email".to_owned());

        let fields = vec![FieldError {
            field_name: "email".into(),
            messages: messages,
        }];

        let (status, body) = body_of(ApiError::Field(Some(fields))).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            body,
            json!({
                "code": "unprocessable_entity",
                "message": "malformed fields",
                "fields": [{"field_name": "email", "messages": ["not an email"]}]
            })
        );
    }
}
