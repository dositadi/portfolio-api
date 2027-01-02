//! The per-IP rate limit around every API route. None of these reach the database.

mod common;

use std::{
    net::SocketAddr,
    time::{Duration, Instant},
};

use api::{
    HttpSettings,
    middleware::{client_rate_limiter, forget_idle_clients},
    routes::routes::Route,
};
use application::ratelimiter::RateLimiterSetting;
use axum::{
    Json, Router,
    body::Body,
    extract::ConnectInfo,
    http::{Request, StatusCode},
    routing::get,
};
use axum_client_ip::ClientIpSource;
use common::{
    TestResponse, send_request, spectest::check_component, test_app_with_routes, test_settings,
    unreachable_pool,
};
use serde_json::json;

const ALICE: [u8; 4] = [203, 0, 113, 1];
const BOB: [u8; 4] = [203, 0, 113, 2];

fn limits(burst_size: u32, refill_secs: u64) -> HttpSettings {
    HttpSettings {
        rate_limit: RateLimiterSetting {
            burst_size,
            per_second: refill_secs,
        },
        ..test_settings()
    }
}

fn test_routes(settings: HttpSettings) -> Router {
    let routes = vec![Route {
        path: "/ping",
        name: "ping",
        method: get(|| async { Json(json!("pong")) }),
    }];
    test_app_with_routes(unreachable_pool(), routes, settings)
}

/// Clones of a router share one limiter, so calls with the same `app` add up.
async fn get_from(app: &Router, ip: [u8; 4], path: &str) -> TestResponse {
    let request = Request::get(path)
        .extension(ConnectInfo(SocketAddr::from((ip, 50_000))))
        .body(Body::empty())
        .expect("valid request");
    send_request(app.clone(), request).await
}

#[tokio::test]
async fn the_request_after_the_burst_is_a_json_429() {
    // A minute per refill, so a slow machine can't earn a request mid-test.
    let app = test_routes(limits(10, 60));

    for n in 1..=10 {
        let res = get_from(&app, ALICE, "/ping").await;
        assert_eq!(res.status, StatusCode::OK, "request {n}: {}", res.body);
    }
    let blocked = get_from(&app, ALICE, "/ping").await;

    assert_eq!(blocked.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(blocked.body["code"], "rate_limited");
    check_component("ErrorResponse", &blocked.body);
}

#[tokio::test]
async fn each_ip_has_its_own_limit() {
    let app = test_routes(limits(1, 60));

    let alice = get_from(&app, ALICE, "/ping").await;
    let alice_again = get_from(&app, ALICE, "/ping").await;
    let bob = get_from(&app, BOB, "/ping").await;

    assert_eq!(alice.status, StatusCode::OK);
    assert_eq!(alice_again.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(bob.status, StatusCode::OK);
}

#[tokio::test]
async fn waiting_for_retry_after_is_enough() {
    let app = test_routes(limits(1, 2));
    get_from(&app, ALICE, "/ping").await;

    let blocked = get_from(&app, ALICE, "/ping").await;
    let wait: u64 = blocked.headers["retry-after"]
        .to_str()
        .expect("ascii")
        .parse()
        .expect("whole seconds");

    // Just under 2 s are left. Rounded down, this would be 1: too early.
    assert_eq!(wait, 2);
    tokio::time::sleep(Duration::from_secs(wait)).await;
    let after = get_from(&app, ALICE, "/ping").await;
    assert_eq!(after.status, StatusCode::OK, "{}", after.body);
}

#[tokio::test]
async fn blocked_responses_keep_the_shared_headers() {
    let app = test_routes(limits(1, 60));
    get_from(&app, ALICE, "/ping").await;

    let blocked = get_from(&app, ALICE, "/ping").await;

    assert_eq!(blocked.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(blocked.headers.contains_key("x-request-id"));
    assert_eq!(blocked.headers["x-frame-options"], "DENY");
    assert_eq!(blocked.headers["content-type"], "application/json");
}

#[tokio::test]
async fn unknown_paths_count_but_the_docs_do_not() {
    let app = test_routes(limits(1, 60));

    let missing = get_from(&app, ALICE, "/nope").await;
    let blocked = get_from(&app, ALICE, "/nope").await;
    let spec = get_from(&app, ALICE, "/openapi.json").await;

    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(blocked.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(spec.status, StatusCode::OK);
}

#[tokio::test]
async fn behind_a_proxy_the_header_decides_and_a_missing_one_is_500() {
    let app = test_routes(HttpSettings {
        ip_source: ClientIpSource::CfConnectingIp,
        ..limits(1, 60)
    });
    // Every request comes from the proxy's address; only the header differs.
    let via_proxy = |client: Option<&str>| {
        let mut request =
            Request::get("/ping").extension(ConnectInfo(SocketAddr::from((ALICE, 50_000))));
        if let Some(ip) = client {
            request = request.header("cf-connecting-ip", ip);
        }
        send_request(
            app.clone(),
            request.body(Body::empty()).expect("valid request"),
        )
    };

    assert_eq!(via_proxy(Some("198.51.100.1")).await.status, StatusCode::OK);
    assert_eq!(via_proxy(Some("198.51.100.2")).await.status, StatusCode::OK);
    assert_eq!(
        via_proxy(Some("198.51.100.1")).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );

    let missing = via_proxy(None).await;
    assert_eq!(missing.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(missing.body["code"], "internal");
    assert_eq!(missing.body["message"], "something wrong happened");
}

#[tokio::test]
async fn idle_clients_are_forgotten() {
    let config = client_rate_limiter(&limits(1, 1)).expect("valid limits");
    let limiter = config.limiter().clone();
    limiter.check_key(&ALICE.into()).expect("first request");
    assert_eq!(limiter.len(), 1);

    let cleanup = tokio::spawn(forget_idle_clients(config, Duration::from_millis(50)));

    let start = Instant::now();
    while !limiter.is_empty() {
        assert!(start.elapsed() < Duration::from_secs(10), "never forgotten");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    cleanup.abort();
}
