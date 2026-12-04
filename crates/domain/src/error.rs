/// Boxed source error, so the domain doesn't depend on sqlx's error type.
/// std::error::Error: satisfies rust std error
/// Send + Sync: for use in concurrents code
/// 'static: should live for as long as the program lives
pub type BoxError = Box<dyn std::error::Error + Send + Sync + 'static>;

#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    #[error("storage is unavailable")]
    Unavailable(#[source] BoxError), //source keeps the source for logs
    #[error("unexpected storage error")]
    Unexpected(#[source] BoxError),
}
