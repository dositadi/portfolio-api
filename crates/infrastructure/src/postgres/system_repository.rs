use domain::{
    beatrate::{HeartBeat, SystemRepository},
    error::RepositoryError,
};
use sqlx::{PgPool, query_scalar};

use crate::postgres::error::map_sqlx;

#[derive(Debug, Clone)]
pub struct PgSytemRepository {
    pool: PgPool,
}

impl PgSytemRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn heart_beat(&self) -> Result<HeartBeat, RepositoryError> {
        let beat_at = query_scalar!(
            r#"
            INSERT INTO heartbeat (id)
            VALUES (1)
            ON CONFLICT (id) DO UPDATE
            SET id = EXCLUDED.id
            RETURNING beat_at
        "#
        )
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx)?;

        Ok(HeartBeat { beat_at })
    }
}

impl SystemRepository for PgSytemRepository {
    async fn beat(&self) -> Result<HeartBeat, RepositoryError> {
        self.heart_beat().await
    }
}
