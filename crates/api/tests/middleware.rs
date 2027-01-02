//! What the middleware adds to every response. None of these reach the database.

mod common;

use std::{collections::HashSet, time::Duration};

use api::{HttpSettings, middleware::RequestId, routes::routes::Route};
use axum::{
    Extension, Json, Router,
    body::Body,
    http::{Request, StatusCode},
    routing::get,
};
use common::{
    TestResponse, send_request, spectest::check_component, test_app_with_routes, test_settings,
    unreachable_pool,
};
use serde_json::{Value, json};
use uuid::Uuid;

async fn panics() -> Json<Value> {
    panic!("secret detail")
}

async fn hangs() -> Json<Value> {
    std::future::pending().await
}

fn test_routes() -> Router {
    let routes = vec![
        Route {
            path: "/panics",
            name: "panics",
            method: get(panics),
        },
        Route {
            path: "/hangs",
            name: "hangs",
            method: get(hangs),
        },
        Route {
            path: "/id",
            name: "the id the handler sees",
            method: get(
                |Extension(RequestId(id)): Extension<RequestId>| async move { Json(json!(id)) },
            ),
        },
    ];
    let settings = HttpSettings {
        request_timeout: Duration::from_millis(100),
        ..test_settings()
    };
    test_app_with_routes(unreachable_pool(), routes, settings)
}

async fn get_path(path: &str) -> TestResponse {
    let request = Request::get(path)
        .header("x-request-id", "sent-by-the-client")
        .body(Body::empty())
        .expect("valid request");
    send_request(test_routes(), request).await
}

#[tokio::test]
async fn a_panic_is_a_json_500_without_its_message() {
    let res = get_path("/panics").await;

    assert_eq!(res.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(res.body["code"], "internal");
    assert!(!res.body.to_string().contains("secret"), "{}", res.body);
    check_component("ErrorResponse", &res.body);
}

#[tokio::test]
async fn every_response_has_the_security_headers() {
    for (path, status) in [
        ("/id", StatusCode::OK),
        ("/nope", StatusCode::NOT_FOUND),
        ("/panics", StatusCode::INTERNAL_SERVER_ERROR),
        ("/hangs", StatusCode::REQUEST_TIMEOUT),
        ("/openapi.json", StatusCode::OK),
    ] {
        let res = get_path(path).await;

        assert_eq!(res.status, status, "{path}");
        for (name, value) in [("x-frame-options", "DENY"), ("x-xss-protection", "0")] {
            let got = res.headers.get(name).map(|v| v.to_str().expect("ascii"));
            assert_eq!(got, Some(value), "{name} on {path}");
        }
    }
}

#[tokio::test]
async fn the_response_carries_the_id_the_handler_saw() {
    let res = get_path("/id").await;

    assert_eq!(res.headers["x-request-id"], res.body.as_str().expect("id"));
}

#[tokio::test]
async fn every_response_gets_its_own_server_made_id() {
    let mut ids = HashSet::new();

    for path in ["/id", "/id", "/nope", "/panics", "/hangs", "/openapi.json"] {
        let res = get_path(path).await;
        let id = res.headers["x-request-id"]
            .to_str()
            .expect("ascii")
            .to_owned();

        assert!(Uuid::parse_str(&id).is_ok(), "{path} sent {id}");
        assert!(ids.insert(id), "{path} reused an id");
    }
}
