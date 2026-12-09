use api::state::AppState;
use axum::http::StatusCode;
use infrastructure::postgres::{self, DatabaseSettings};
use sqlx::PgPool;

use crate::common::{get, spectest::check_response};

mod common;

/// `#[sqlx::test]` creates a fresh database for this test, runs the
/// migrations in it, passes the pool in, and drops the database afterwards.
#[sqlx::test(migrations = "../../migrations")]
async fn healthy_database_returns_200(pool: PgPool) {
    let app = api::app(api::state::AppState::new(pool));

    let res = get(app, "/healthz").await;

    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["status"], "ok");
    check_response("get", "/healthz", 200, &res.body);
}

#[sqlx::test(migrations = "../../migrations")]
async fn heartbeat_keeps_a_single_row(pool: PgPool) {
    let app = api::app(AppState::new(pool.clone()));

    get(app.clone(), "/healthz").await;
    get(app, "/healthz").await;

    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM heartbeat")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(rows, 1); // upsert, not insert
}

#[tokio::test]
async fn unreachable_database_returns_503() {
    // Nothing listens on port 1, so every connection attempt fails fast.
    let settings = DatabaseSettings {
        url: "postgres://nobody:nothing@127.0.0.1:1/none".into(),
        max_connections: 1,
        acquired_timeout_secs: 1,
    };
    let pool = postgres::connect(&settings).expect("lazy pool");
    let app = api::app(AppState::new(pool));

    let res = get(app, "/healthz").await;

    assert_eq!(res.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(res.body["error"]["code"], "db_unavailable");
    check_response("get", "/healthz", 503, &res.body);
}

#[tokio::test]
async fn unknown_path_returns_json_404() {
    let pool = postgres::connect(&DatabaseSettings {
        url: "postgres://unused@127.0.0.1:1/unused".into(),
        max_connections: 1,
        acquired_timeout_secs: 1,
    })
    .expect("lazy pool");

    let res = get(api::app(AppState::new(pool)), "/nope").await;

    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.body["error"]["code"], "not_found");
}
