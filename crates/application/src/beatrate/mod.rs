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
