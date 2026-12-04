//! Map sqlx errors to the domain's `RepositoryError`.

use domain::{
    error::RepositoryError,
    system::{HeartBeat, SystemRepository},
};
use sqlx::{PgPool, Row};
use time::OffsetDateTime;

use crate::postgres::error::map_sqlx;

#[derive(Debug, Clone)]
pub struct PgSystemRepository {
    pool: PgPool,
}

impl PgSystemRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl SystemRepository for PgSystemRepository {
    async fn beat(&self) -> Result<HeartBeat, RepositoryError> {
        let row = sqlx::query(
            r#"
            INSERT INTO heartbeat (id, beat_at) VALUES (1, now())
            ON CONFLICT (id) DO 
            UPDATE SET beat_at = EXCLUDED.beat_at
            RETURNING beat_at 
            "#,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx)?;

        let beat_at: OffsetDateTime = row.try_get("beat_at").map_err(map_sqlx)?;

        Ok(HeartBeat { beat_at: beat_at })
    }
}
