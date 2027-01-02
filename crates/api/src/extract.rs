use axum::{
    Json,
    body::Bytes,
    extract::{FromRequest, FromRequestParts, Path, Query, Request},
    http::{StatusCode, header},
};
use serde::{Serialize, de::DeserializeOwned};
use validator::Validate;

use crate::errors::ApiError;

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
            .map_err(|rejection| match rejection.status() {
                StatusCode::PAYLOAD_TOO_LARGE => ApiError::PayloadTooLarge,
                // The body broke off or was malformed on the way in.
                _ => ApiError::BadRequest,
            })?;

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

/// A path parameter. Anything that doesn't parse into `T` is a 404: a malformed
/// id is simply something that doesn't exist. There's no `Validate` here, so ids
/// like `Uuid` work; extra rules belong in `T`'s own `Deserialize`.
#[derive(Debug, Clone)]
pub struct AppPath<T>(pub T);

impl<S, T> FromRequestParts<S> for AppPath<T>
where
    T: DeserializeOwned + Send,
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

        Ok(Self(data))
    }
}
