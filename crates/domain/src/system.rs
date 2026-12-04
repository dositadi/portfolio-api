use time::OffsetDateTime;

use crate::error::RepositoryError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeartBeat {
    pub beat_at: OffsetDateTime,
}

pub trait SystemRepository: Send + Sync {
    /// Record a heartbeat and return it.
    fn beat(&self) -> impl Future<Output = Result<HeartBeat, RepositoryError>> + Send;
}
