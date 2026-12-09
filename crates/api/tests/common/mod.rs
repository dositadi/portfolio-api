//! Helpers shared by the API integration tests.
#![allow(dead_code, reason = "each test file uses a different subset")]

use axum::{
    Router,
    body::{Body, to_bytes},
    extract::Request,
    http::StatusCode,
};
use tower::ServiceExt;

pub mod spectest;

/// A response read fully into memory.
pub struct TestResponse {
    pub status: StatusCode,
    pub body: serde_json::Value,
}

/// Send `GET path` to the app in-process and parse the JSON body.
pub async fn get(app: Router, path: &str) -> TestResponse {
    let request = Request::get(path)
        .body(Body::empty())
        .expect("valid request");

    let response = app.oneshot(request).await.expect("router never fails");

    let status = response.status();

    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("read body");
    let body = serde_json::from_slice(&bytes).expect("JSON body");
    TestResponse { status, body }
}
