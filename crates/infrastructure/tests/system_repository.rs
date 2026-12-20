//! `PgSytemRepository` against a real Postgres.
//!
//! `#[sqlx::test]` creates a fresh database for each test from `DATABASE_URL`,
//! runs the migrations in it, and drops it afterwards.

use domain::beatrate::SystemRepository;
use infrastructure::postgres::system_repository::PgSytemRepository;
use sqlx::PgPool;

async fn row_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM heartbeat")
        .fetch_one(pool)
        .await
        .expect("count rows")
}

#[sqlx::test(migrations = "../../migrations")]
async fn first_beat_creates_the_row(pool: PgPool) {
    let repo = PgSytemRepository::new(pool.clone());

    repo.beat().await.expect("beat");

    assert_eq!(row_count(&pool).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn every_beat_moves_beat_at_forward(pool: PgPool) {
    let repo = PgSytemRepository::new(pool.clone());

    let first = repo.beat().await.expect("first beat");
    let second = repo.beat().await.expect("second beat");

    // Regression: the upsert used to update only `id`, so `beat_at` stayed at
    // the first insert's time forever.
    assert!(
        second.beat_at > first.beat_at,
        "beat_at didn't move: {} then {}",
        first.beat_at,
        second.beat_at
    );
    assert_eq!(row_count(&pool).await, 1, "the table holds one row, always");
}

#[sqlx::test(migrations = "../../migrations")]
async fn returned_time_is_what_was_stored(pool: PgPool) {
    let repo = PgSytemRepository::new(pool.clone());

    let beat = repo.beat().await.expect("beat");
    let stored: time::OffsetDateTime =
        sqlx::query_scalar("SELECT beat_at FROM heartbeat WHERE id = 1")
            .fetch_one(&pool)
            .await
            .expect("read row");

    assert_eq!(beat.beat_at, stored);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_table_refuses_a_second_row(pool: PgPool) {
    let result = sqlx::query("INSERT INTO heartbeat (id) VALUES (2)")
        .execute(&pool)
        .await;

    assert!(result.is_err(), "CHECK (id = 1) should reject id 2");
}
