use domain::{
    error::RepositoryError,
    system::{HeartBeat, SystemRepository},
};

#[derive(Debug, Clone)]
pub struct HealthService<R> {
    repo: R,
}

impl<R: SystemRepository> HealthService<R> {
    pub fn new(repo: R) -> Self {
        Self { repo }
    }

    /// Write a heartbeat. A successful write proves the DB is up
    pub async fn check(&self) -> Result<HeartBeat, RepositoryError> {
        self.repo.beat().await
    }
}

// tests
#[cfg(test)]
mod tests {
    use super::*;
    use mockall::mock;
    use std::future::{self, Future};
    use time::{macros::datetime};

    mock! {
        Repo{}
        impl SystemRepository for Repo {
            fn beat(&self) -> impl Future <Output=Result<HeartBeat,domain::error::RepositoryError>> + Send;
        }
    }

    #[tokio::test]
    async fn check_returns_the_heartbeat() {
        let beat = HeartBeat {
            beat_at: datetime!(2026-12-03 12:00 UTC),
        };
        let mut repo = MockRepo::new();

        repo.expect_beat()
            .times(1)
            .returning(move || Box::pin(std::future::ready(Ok(beat))));

        let got = HealthService::new(repo).check().await;

        assert!(matches!(got, Ok(b) if b == beat))
    }

    #[tokio::test]
    async fn check_passes_storage_errors_through() {
        let mut repo = MockRepo::new();

        repo.expect_beat().returning(move || {
            Box::pin(future::ready(Err(RepositoryError::Unavailable(
                "down".into(),
            ))))
        });

        let got = HealthService::new(repo).check().await;

        assert!(matches!(got, Err(RepositoryError::Unavailable(_))));
    }
}
