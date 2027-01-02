//! Helpers shared by the API integration tests.
#![allow(dead_code, reason = "each test file uses a different subset")]

pub mod spectest;

use std::{net::SocketAddr, time::Duration};

use api::{
    HttpSettings,
    middleware::client_rate_limiter,
    routes::{
        app,
        routes::{Route, routes},
    },
    state::AppState,
};
use application::ratelimiter::RateLimiterSetting;
use axum::{
    Router,
    body::{Body, to_bytes},
    extract::ConnectInfo,
    http::{HeaderMap, Method, Request, StatusCode},
};
use axum_client_ip::ClientIpSource;
use sqlx::{PgPool, postgres::PgPoolOptions};
use tower::ServiceExt; // `.oneshot()`: send one request to the router without a server

/// A response read fully into memory.
#[derive(Debug)]
pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: serde_json::Value,
}

/// The real app (same routes and middleware as `main`), with a 10 s timeout.
pub async fn test_app(pool: PgPool) -> Router {
    test_app_with_timeout(pool, Duration::from_secs(10)).await
}

pub async fn test_app_with_timeout(pool: PgPool, request_timeout: Duration) -> Router {
    let settings = HttpSettings {
        request_timeout,
        ..test_settings()
    };
    test_app_with_routes(pool, routes(), settings)
}

/// Settings for tests. Change one with `HttpSettings { body_limit: 10, ..test_settings() }`.
pub fn test_settings() -> HttpSettings {
    HttpSettings {
        port: 0, // unused: `oneshot` doesn't bind a port
        request_timeout: Duration::from_secs(10),
        ip_source: ClientIpSource::ConnectInfo,
        body_limit: 1 << 20,
        rate_limit: RateLimiterSetting {
            burst_size: 10,
            per_second: 1,
        },
    }
}

/// The real middleware around routes the test makes up, for behaviour no real
/// endpoint shows yet (a handler that panics, one that reads a body).
pub fn test_app_with_routes(pool: PgPool, routes: Vec<Route>, settings: HttpSettings) -> Router {
    let limiter = client_rate_limiter(&settings).expect("valid limits");
    app(AppState::init(pool), routes, settings, limiter)
}

/// A pool that can never connect: nothing listens on port 1, so every
/// acquire fails fast. For tests that want the database down, or never reach it.
pub fn unreachable_pool() -> PgPool {
    PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_millis(500))
        .connect_lazy("postgres://nobody:nothing@127.0.0.1:1/none")
        .expect("lazy pool never connects up front")
}

/// Send `method path` to the app in-process and parse the JSON body.
pub async fn send(app: Router, method: Method, path: &str) -> TestResponse {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .body(Body::empty())
        .expect("valid request");

    send_request(app, request).await
}

/// Like [`send`], for requests that need their own headers or body. The client is
/// 127.0.0.1 unless the request says otherwise (a real server fills this in).
pub async fn send_request(app: Router, mut request: Request<Body>) -> TestResponse {
    request
        .extensions_mut()
        .get_or_insert_with(|| ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 50_000))));

    let response = app.oneshot(request).await.expect("the router never fails");

    let status = response.status();
    let headers = response.headers().clone();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("read body");
    let body = serde_json::from_slice(&bytes)
        .unwrap_or_else(|e| panic!("{status} body isn't JSON ({e}): {bytes:?}"));

    TestResponse {
        status,
        headers,
        body,
    }
}

pub async fn get(app: Router, path: &str) -> TestResponse {
    send(app, Method::GET, path).await
}
