use axum::{
    body::Body,
    extract::Request,
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::errors::ApiError;

pub async fn handle_axum_default_response(req: Request, next: Next) -> Response<Body> {
    let res = next.run(req).await;

    let body = match res.status() {
        StatusCode::REQUEST_TIMEOUT => ApiError::Timeout.into_response(),
        StatusCode::BAD_REQUEST => ApiError::BadRequest.into_response(),
        StatusCode::UNPROCESSABLE_ENTITY => ApiError::UnprocessableEntity.into_response(),
        _ => res,
    };

    body
}
