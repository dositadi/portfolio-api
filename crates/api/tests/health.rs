//! `GET /healthz` through the whole app: routing, middleware, handler,
//! service, repository and a real Postgres.

mod common;

use std::time::Duration;

use axum::http::StatusCode;
use common::{get, spectest::check_response, test_app, test_app_with_timeout, unreachable_pool};
use sqlx::PgPool;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

fn beat_at(body: &serde_json::Value) -> OffsetDateTime {
    let raw = body["beat_at"].as_str().expect("beat_at is a string");
    OffsetDateTime::parse(raw, &Rfc3339).expect("beat_at is RFC 3339")
}

#[sqlx::test(migrations = "../../migrations")]
async fn healthy_database_returns_200(pool: PgPool) {
    let res = get(test_app(pool).await, "/healthz").await;

    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["code"], "200");
    assert_eq!(res.body["message"], "database is healthy");
    check_response("get", "/healthz", 200, &res.body);
}

#[sqlx::test(migrations = "../../migrations")]
async fn beat_at_is_fresh_on_every_call(pool: PgPool) {
    let first = get(test_app(pool.clone()).await, "/healthz").await;
    let second = get(test_app(pool).await, "/healthz").await;

    // Regression: the upsert used to keep the first insert's time forever.
    assert!(
        beat_at(&second.body) > beat_at(&first.body),
        "beat_at didn't move: {} then {}",
        first.body["beat_at"],
        second.body["beat_at"]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn beat_at_is_close_to_now(pool: PgPool) {
    let res = get(test_app(pool).await, "/healthz").await;

    let age = OffsetDateTime::now_utc() - beat_at(&res.body);
    assert!(
        age.abs() < time::Duration::seconds(5),
        "beat_at is {age} old"
    );
}

#[tokio::test]
async fn unreachable_database_returns_503() {
    let res = get(test_app(unreachable_pool()).await, "/healthz").await;

    assert_eq!(res.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(res.body["code"], "unavailable");
    check_response("get", "/healthz", 503, &res.body);
}

#[sqlx::test(migrations = "../../migrations")]
async fn slow_database_returns_408_timeout(pool: PgPool) {
    // Make the database slow for real: another transaction locks the
    // heartbeat row, so the handler's upsert waits until we let go.
    sqlx::query("INSERT INTO heartbeat (id) VALUES (1)")
        .execute(&pool)
        .await
        .expect("create the row");
    let mut lock = pool.begin().await.expect("begin");
    sqlx::query("SELECT 1 FROM heartbeat WHERE id = 1 FOR UPDATE")
        .execute(&mut *lock)
        .await
        .expect("lock the row");

    let app = test_app_with_timeout(pool, Duration::from_millis(200)).await;
    let res = get(app, "/healthz").await;

    assert_eq!(res.status, StatusCode::REQUEST_TIMEOUT);
    assert_eq!(res.body["code"], "timeout");
    check_response("get", "/healthz", 408, &res.body);

    lock.rollback().await.expect("release the lock");
}

#[sqlx::test(migrations = "../../migrations")]
async fn security_headers_are_set(pool: PgPool) {
    let res = get(test_app(pool).await, "/healthz").await;

    assert_eq!(res.headers["x-frame-options"], "DENY");
    assert_eq!(res.headers["x-xss-protection"], "0");
}
