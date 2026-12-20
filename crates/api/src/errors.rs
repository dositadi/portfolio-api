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
        let fields = vec![FieldError {
            field_name: "email".into(),
            message: "not an email".into(),
        }];

        let (status, body) = body_of(ApiError::Field(Some(fields))).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            body,
            json!({
                "code": "unprocessable_entity",
                "message": "malformed fields",
                "fields": [{"field_name": "email", "message": "not an email"}]
            })
        );
    }
}
