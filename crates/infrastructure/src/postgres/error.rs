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

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    fn is_unavailable(err: sqlx::Error) -> bool {
        matches!(map_sqlx(err), RepositoryError::Unavailable(_))
    }

    #[test]
    fn connection_problems_are_unavailable() {
        assert!(is_unavailable(sqlx::Error::PoolTimedOut));
        assert!(is_unavailable(sqlx::Error::PoolClosed));
        assert!(is_unavailable(sqlx::Error::Io(io::Error::from(
            io::ErrorKind::ConnectionRefused
        ))));
        assert!(is_unavailable(sqlx::Error::Tls(
            io::Error::other("bad certificate").into()
        )));
    }

    #[test]
    fn everything_else_is_unexpected() {
        assert!(!is_unavailable(sqlx::Error::RowNotFound));
        assert!(!is_unavailable(sqlx::Error::ColumnNotFound(
            "beat_at".into()
        )));
        assert!(!is_unavailable(sqlx::Error::Protocol(
            "garbled message".into()
        )));
    }

    #[test]
    fn the_original_error_is_kept_as_the_source() {
        let mapped = map_sqlx(sqlx::Error::PoolTimedOut);

        let source = std::error::Error::source(&mapped).expect("has a source");

        assert_eq!(source.to_string(), sqlx::Error::PoolTimedOut.to_string());
    }
}
