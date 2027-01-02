//! `AppJson`, `AppQuery` and `AppPath`: what a handler gets, and what the
//! client is told when the input is bad. None of these reach the database.

mod common;

use api::{
    HttpSettings,
    extract::{AppJson, AppPath, AppQuery},
    routes::routes::Route,
};
use axum::{
    Json, Router,
    body::Body,
    extract::DefaultBodyLimit,
    http::{Request, StatusCode, header},
    routing::{get, post},
};
use common::{
    TestResponse, send_request, spectest::check_component, test_app_with_routes, test_settings,
    unreachable_pool,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;
use validator::Validate;

/// Far below both the real default and axum's own 2 MB, so these tests only pass
/// if the app uses the setting.
const BODY_LIMIT: usize = 1_024;

#[derive(Deserialize, Validate)]
struct Plant {
    #[validate(length(min = 3, message = "too short"))]
    name: String,
}

#[derive(Deserialize, Validate)]
struct Page {
    #[validate(range(min = 1))]
    page: u32,
}

async fn create(AppJson(plant): AppJson<Plant>) -> Json<Value> {
    Json(json!(plant.name))
}

fn test_routes() -> Router {
    let routes = vec![
        Route {
            path: "/plants",
            name: "create",
            method: post(create),
        },
        Route {
            path: "/plants/import",
            name: "a route with its own, larger limit",
            method: post(create).layer(DefaultBodyLimit::max(2 * BODY_LIMIT)),
        },
        Route {
            path: "/plants/list",
            name: "list",
            method: get(|AppQuery(q): AppQuery<Page>| async move { Json(json!(q.page)) }),
        },
        Route {
            path: "/plants/{id}",
            name: "one",
            method: get(|AppPath(id): AppPath<Uuid>| async move { Json(json!(id)) }),
        },
    ];
    let settings = HttpSettings {
        body_limit: BODY_LIMIT,
        ..test_settings()
    };
    test_app_with_routes(unreachable_pool(), routes, settings)
}

async fn post_as(path: &str, content_type: Option<&str>, body: impl Into<Body>) -> TestResponse {
    let mut request = Request::post(path);
    if let Some(value) = content_type {
        request = request.header(header::CONTENT_TYPE, value);
    }
    send_request(
        test_routes(),
        request.body(body.into()).expect("valid request"),
    )
    .await
}

async fn get_path(path: &str) -> TestResponse {
    let request = Request::get(path)
        .body(Body::empty())
        .expect("valid request");
    send_request(test_routes(), request).await
}

/// The status, the error code, and a body that matches the spec.
fn assert_error(res: &TestResponse, status: StatusCode, code: &str, what: &str) {
    assert_eq!(res.status, status, "{what}: {}", res.body);
    assert_eq!(res.body["code"], code, "{what}");
    check_component("ErrorResponse", &res.body);
}

/// Valid JSON, padded with spaces to exactly `size` bytes.
fn plant_of_size(size: usize) -> Vec<u8> {
    let mut body = br#"{"name":"fern"}"#.to_vec();
    body.resize(size, b' ');
    body
}

#[tokio::test]
async fn json_is_accepted_with_or_without_a_charset() {
    for content_type in [
        "application/json",
        "application/json; charset=utf-8",
        "application/json;charset=utf-8",
        "Application/JSON",
    ] {
        let res = post_as("/plants", Some(content_type), r#"{"name":"fern"}"#).await;

        assert_eq!(res.status, StatusCode::OK, "{content_type}: {}", res.body);
        assert_eq!(res.body, "fern");
    }
}

#[tokio::test]
async fn other_content_types_are_415() {
    for content_type in [None, Some("text/plain"), Some("application/jsonp")] {
        let res = post_as("/plants", content_type, r#"{"name":"fern"}"#).await;

        assert_error(
            &res,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported_media_type",
            &format!("{content_type:?}"),
        );
    }
}

#[tokio::test]
async fn unreadable_json_is_422_without_parser_details() {
    for body in ["", "{", r#"{"name":5}"#, "{}"] {
        let res = post_as("/plants", Some("application/json"), body).await;

        assert_error(
            &res,
            StatusCode::UNPROCESSABLE_ENTITY,
            "unprocessable_entity",
            body,
        );
        assert_eq!(res.body["message"], "unprocessable entity", "{body}");
    }
}

#[tokio::test]
async fn invalid_fields_are_named_in_the_422() {
    let res = post_as("/plants", Some("application/json"), r#"{"name":"ab"}"#).await;

    assert_error(
        &res,
        StatusCode::UNPROCESSABLE_ENTITY,
        "unprocessable_entity",
        "short name",
    );
    assert_eq!(
        res.body["fields"],
        json!([{"field_name": "name", "messages": ["too short"]}])
    );
}

#[tokio::test]
async fn body_limit_is_exact() {
    let json = Some("application/json");

    let at_limit = post_as("/plants", json, plant_of_size(BODY_LIMIT)).await;
    let over = post_as("/plants", json, plant_of_size(BODY_LIMIT + 1)).await;

    assert_eq!(at_limit.status, StatusCode::OK, "{}", at_limit.body);
    assert_error(
        &over,
        StatusCode::PAYLOAD_TOO_LARGE,
        "payload_too_large",
        "one byte over",
    );
    // No size in the message: a route can have its own limit.
    assert_eq!(over.body["message"], "payload too large");
}

#[tokio::test]
async fn a_route_can_raise_its_own_body_limit() {
    let body = plant_of_size(BODY_LIMIT + 1);

    let res = post_as("/plants/import", Some("application/json"), body).await;

    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
}

#[tokio::test]
async fn query_values_are_parsed_and_validated() {
    let ok = get_path("/plants/list?page=2").await;
    let unparsable = get_path("/plants/list?page=two").await;
    let invalid = get_path("/plants/list?page=0").await;

    assert_eq!((ok.status, ok.body), (StatusCode::OK, json!(2)));
    assert_error(
        &unparsable,
        StatusCode::BAD_REQUEST,
        "bad_request",
        "page=two",
    );
    assert_error(
        &invalid,
        StatusCode::UNPROCESSABLE_ENTITY,
        "unprocessable_entity",
        "page=0",
    );
}

#[tokio::test]
async fn a_malformed_id_is_404() {
    let id = "67e55044-10b1-426f-9247-bb680e5fe0c8";

    let ok = get_path(&format!("/plants/{id}")).await;
    let bad = get_path("/plants/not-a-uuid").await;

    assert_eq!((ok.status, ok.body), (StatusCode::OK, json!(id)));
    assert_error(&bad, StatusCode::NOT_FOUND, "not_found", "not-a-uuid");
}
