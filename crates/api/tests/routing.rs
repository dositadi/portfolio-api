//! The fallbacks every route shares. None of these reach the database.

mod common;

use axum::http::{Method, StatusCode};
use common::{get, send, spectest::check_component, test_app, unreachable_pool};

#[tokio::test]
async fn unknown_path_returns_json_404() {
    let res = get(test_app(unreachable_pool()).await, "/nope").await;

    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.body["code"], "not_found");
    check_component("ErrorResponse", &res.body);
}

#[tokio::test]
async fn wrong_method_returns_json_405() {
    for method in [Method::POST, Method::PUT, Method::DELETE] {
        let res = send(
            test_app(unreachable_pool()).await,
            method.clone(),
            "/healthz",
        )
        .await;

        assert_eq!(res.status, StatusCode::METHOD_NOT_ALLOWED, "{method}");
        assert_eq!(res.body["code"], "method_not_allowed", "{method}");
        check_component("ErrorResponse", &res.body);
    }
}

#[tokio::test]
async fn error_responses_carry_security_headers_too() {
    let res = get(test_app(unreachable_pool()).await, "/nope").await;

    assert_eq!(res.headers["x-frame-options"], "DENY");
}
