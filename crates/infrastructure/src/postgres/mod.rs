use domain::error::RepositoryError;
use sqlx::PgPool;

use crate::postgres::{
    error::map_sqlx,
    postgres::{PostgresSettings, connect},
};

pub mod error;
pub mod postgres;
pub mod system_repository;

#[derive(Debug, Clone)]
pub struct Postgres(PgPool);

impl Postgres {
    #[must_use]
    pub fn new(settings: PostgresSettings) -> Result<Self, RepositoryError> {
        Ok(Self(connect(settings).map_err(map_sqlx)?))
    }

    #[must_use]
    pub fn get_pool(&self) -> PgPool {
        self.0.clone()
    }

    pub async fn close(&self) {
        self.0.close().await
    }
}
