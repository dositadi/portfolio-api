use sqlx::PgPool;

use crate::postgres::postgres::{PostgresSettings, connect};

pub mod postgres;
pub mod error;
pub mod system_repository;

type PostgresError = Box<dyn std::error::Error + Send + Sync + 'static>;

#[derive(Debug, Clone)]
pub struct Postgres(pub PgPool);

impl Postgres {
    pub fn new(settings: PostgresSettings) -> Result<Self, PostgresError> {
        Ok(Self(connect(settings)?))
    }
}
