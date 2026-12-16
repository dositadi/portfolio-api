use std::time::Duration;

use secrecy::{ExposeSecret, SecretString};
use sqlx::{PgPool, postgres::PgPoolOptions};

#[derive(Debug, Clone)]
pub struct PostgresSettings {
    pub url: SecretString,
    pub max_connection: u32,
    pub acquire_timeout: Duration,
    pub idle_timeout: Duration,
    pub max_lifetime: Duration,
}

pub fn connect(settings: PostgresSettings) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(settings.max_connection)
        .acquire_timeout(settings.acquire_timeout)
        .idle_timeout(settings.idle_timeout)
        .max_lifetime(settings.max_lifetime)
        .connect_lazy(settings.url.expose_secret())
}

#[derive(Debug, thiserror::Error)]
pub enum MigrateError {
    #[error("migration failed")]
    Postgres(#[from] sqlx::migrate::MigrateError),
    #[error("river migration failed {0:}")]
    River(#[source] riverqueue::migrate::Error),
}

pub async fn migrate(pool: &PgPool) -> Result<Vec<i64>, MigrateError> {
    sqlx::migrate!("../../migrations").run(pool).await?;

    riverqueue::migrate::PostgresMigrator::new(pool.clone())
        .migrate_up()
        .await
        .map_err(MigrateError::River)
}
