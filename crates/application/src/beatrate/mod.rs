use domain::{
    beatrate::{HeartBeat, SystemRepository},
    error::RepositoryError,
};

#[derive(Debug, Clone)]
pub struct HealthService<R>
where
    R: SystemRepository,
{
    repo: R,
}

impl<R> HealthService<R>
where
    R: SystemRepository,
{
    #[must_use]
    pub fn new(repo: R) -> Self {
        Self { repo }
    }

    pub async fn check(&self) -> Result<HeartBeat, RepositoryError> {
        self.repo.beat().await
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    /// What the fake repository answers with.
    #[derive(Debug, Clone, Copy)]
    enum Outcome {
        Beat,
        Down,
        Broken,
    }

    /// A hand-written stand-in for the database: no Postgres needed.
    #[derive(Debug, Clone, Copy)]
    struct FakeRepo(Outcome);

    const BEAT_AT: time::OffsetDateTime = time::OffsetDateTime::UNIX_EPOCH;

    impl SystemRepository for FakeRepo {
        // Nothing to await, so hand back a future that's already finished.
        fn beat(&self) -> impl Future<Output = Result<HeartBeat, RepositoryError>> + Send {
            std::future::ready(match self.0 {
                Outcome::Beat => Ok(HeartBeat { beat_at: BEAT_AT }),
                Outcome::Down => Err(RepositoryError::Unavailable(
                    io::Error::other("connection refused").into(),
                )),
                Outcome::Broken => Err(RepositoryError::Unexpected(
                    io::Error::other("bad row").into(),
                )),
            })
        }
    }

    #[tokio::test]
    async fn check_returns_the_repository_heartbeat() {
        let service = HealthService::new(FakeRepo(Outcome::Beat));

        let beat = service.check().await.expect("healthy repository");

        assert_eq!(beat.beat_at, BEAT_AT);
    }

    #[tokio::test]
    async fn check_passes_unavailable_through() {
        let service = HealthService::new(FakeRepo(Outcome::Down));

        let err = service.check().await.expect_err("repository is down");

        assert!(
            matches!(err, RepositoryError::Unavailable(_)),
            "got {err:?}"
        );
    }

    #[tokio::test]
    async fn check_passes_unexpected_through() {
        let service = HealthService::new(FakeRepo(Outcome::Broken));

        let err = service.check().await.expect_err("repository is broken");

        assert!(matches!(err, RepositoryError::Unexpected(_)), "got {err:?}");
    }
}
