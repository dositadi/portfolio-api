use std::error::Error;

type BoxError = Box<dyn Error + Send + Sync + 'static>;

#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    #[error("database unavailable")]
    Unavailable(#[source] BoxError),
    #[error("unexpected event happened")]
    Unexpected(#[source] BoxError),
}
