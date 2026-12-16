use std::{fmt::Display, string::ParseError, time::Duration};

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

pub type PgError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, Clone)]
pub struct Postgres(pub PgPool);

impl From<sqlx::PgPool> for Postgres {
    fn from(value: sqlx::PgPool) -> Self {
        Self(value)
    }
}

#[derive(Debug, thiserror::Error)]

pub enum PostgresError {
    Unavailable(#[from] PgError),
    ParseError(#[from] ParseError),
}

impl Display for PostgresError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Unavailable")
    }
}

impl Postgres {
    pub fn connect(settings: PostgresSettings) -> Result<Self, sqlx::Error> {
        PgPoolOptions::new()
            .max_connections(settings.max_connection)
            .acquire_timeout(settings.acquire_timeout)
            .idle_timeout(settings.idle_timeout)
            .max_lifetime(settings.max_lifetime)
            .connect_lazy(settings.url.expose_secret())
            .map(Postgres)
    }
}

#[derive(Debug, Clone)]
pub struct Migrate;

#[derive(Debug, thiserror::Error)]
pub enum MigrateError {
    #[error("migration failed")]
    Postgres(#[from] sqlx::migrate::MigrateError),
    #[error("river migration failed")]
    River(#[source] riverqueue::migrate::Error),
}
