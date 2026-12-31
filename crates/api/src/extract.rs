use axum::{
    Json,
    body::Bytes,
    extract::{DefaultBodyLimit, FromRequest, FromRequestParts, Path, Query, Request},
    http::header,
};
use serde::{Serialize, de::DeserializeOwned};
use validator::Validate;

use crate::errors::ApiError;

pub const MAX_BODY_SIZE: usize = 3 << 20;

#[derive(Debug, Clone, Serialize)]
pub struct AppJson<T>(pub T)
where
    T: DeserializeOwned + Validate;

impl<S, T> FromRequest<S> for AppJson<T>
where
    T: serde::de::DeserializeOwned + Validate,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let is_json = req
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(";").next())
            .is_some_and(|value| value.eq_ignore_ascii_case("application/json"));

        if !is_json {
            return Err(ApiError::UnsupportedMediaType);
        }

        let bytes = Bytes::from_request(req, state)
            .await
            .map_err(|_| ApiError::PayloadTooLarge(MAX_BODY_SIZE))?;

        let Json(data) =
            Json::<T>::from_bytes(&bytes).map_err(|_| ApiError::UnprocessableEntity)?;

        data.validate()?;

        Ok(Self(data))
    }
}

#[derive(Debug, Clone)]
pub struct AppQuery<T>(pub T)
where
    T: DeserializeOwned + Validate;

impl<S, T> FromRequestParts<S> for AppQuery<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Validate,
{
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &S,
    ) -> Result<Self, Self::Rejection> {
        let Query(data) = Query::<T>::from_request_parts(parts, state)
            .await
            .map_err(|_| ApiError::BadRequest)?;

        data.validate()?;

        Ok(Self(data))
    }
}

#[derive(Debug, Clone)]
pub struct AppPath<T>(pub T)
where
    T: DeserializeOwned + Validate;

impl<S, T> FromRequestParts<S> for AppPath<T>
where
    T: DeserializeOwned + Validate + Send,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &S,
    ) -> Result<Self, Self::Rejection> {
        let Path(data) = Path::<T>::from_request_parts(parts, state)
            .await
            .map_err(|_| ApiError::NotFound)?;

        data.validate()?; // should return 404 for bad Id

        Ok(AppPath(data))
    }
}
