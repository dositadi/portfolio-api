use domain::error::RepositoryError;

/// Turn a sqlx error into a domain error. Connection problems become
pub(crate) fn map_sqlx(err: sqlx::Error) -> RepositoryError {
    match err {
        sqlx::Error::PoolTimedOut
        | sqlx::Error::Io(_)
        | sqlx::Error::Tls(_)
        | sqlx::Error::PoolClosed => RepositoryError::Unavailable(Box::new(err)),
        other => RepositoryError::Unexpected(Box::new(other)),
    }
}


