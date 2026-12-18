use crate::error::RepositoryError;

#[derive(Debug, Clone)]
pub struct HeartBeat {
    pub beat_at: time::OffsetDateTime,
}

pub trait SystemRepository: Send + Sync {
    fn beat(&self) -> impl Future<Output = Result<HeartBeat, RepositoryError>> + Send;
}

