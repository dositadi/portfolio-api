use governor::middleware::StateInformationMiddleware;
use tower_governor::key_extractor::KeyExtractor;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateLimiterSetting {
    pub burst_size: u32,
    pub per_second: u64,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum RateLimiterSettingError {
    #[error("invalid field: {0}. reason: {0} must be greater than zero")]
    InvalidField(String),
}

impl RateLimiterSetting {
    pub fn validate(&self) -> Result<(), RateLimiterSettingError> {
        if self.burst_size.le(&0) {
            return Err(RateLimiterSettingError::InvalidField(
                "burst_size".to_owned(),
            ));
        }

        if self.per_second.le(&0) {
            return Err(RateLimiterSettingError::InvalidField(
                "per_second".to_owned(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, thiserror::Error)]
#[error("failed to build the ratelimiter")]
pub struct BuildRateLimitError;

pub trait RateLimiter<K>
where
    K: KeyExtractor,
{
    fn rate_limit_builder(
        &self,
    ) -> Result<
        tower_governor::governor::GovernorConfig<K, StateInformationMiddleware>,
        BuildRateLimitError,
    >;
}
