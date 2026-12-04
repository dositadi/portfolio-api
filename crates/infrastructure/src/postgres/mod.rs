mod error;
mod system_repository;

use std::time::Duration;

use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use sqlx::postgres::PgPoolOptions;
// Re-exported so `api` can name the pool type without depending on sqlx.
pub use sqlx::PgPool;
pub use system_repository::PgSystemRepository;

#[derive(Debug, Clone, Deserialize)]
pub struct DatabaseSettings {
    pub url: SecretString,
    #[serde(default = "default_max_connections")]
    pub max_connections: u32,
    #[serde(default = "default_acquired_timeout_secs")]
    pub acquired_timeout_secs: u64,
}

fn default_max_connections() -> u32 {
    5
}

fn default_acquired_timeout_secs() -> u64 {
    3
}

/// Open the connection pool. `connect_lazy` doesn't touch the network yet,
/// so the server can start (and report 503 on /healthz) while the DB is down.
pub fn connect(settings: &DatabaseSettings) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(settings.max_connections)
        .acquire_timeout(Duration::from_secs(settings.acquired_timeout_secs))
        .connect_lazy(settings.url.expose_secret())
}

pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("../../migrations").run(pool).await
}
