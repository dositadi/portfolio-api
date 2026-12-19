use domain::error::RepositoryError;

pub fn map_sqlx(err: sqlx::Error) -> RepositoryError {
    match err {
        sqlx::Error::PoolClosed
        | sqlx::Error::Io(_)
        | sqlx::Error::Tls(_)
        | sqlx::Error::PoolTimedOut => RepositoryError::Unavailable(err.into()),
        _ => RepositoryError::Unexpected(err.into()),
    }
}

