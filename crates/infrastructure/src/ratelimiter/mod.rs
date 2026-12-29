use application::ratelimiter::{self, BuildRateLimitError, RateLimiter, RateLimiterSettingError};
use governor::middleware::StateInformationMiddleware;
use tower_governor::{governor::GovernorConfigBuilder, key_extractor::KeyExtractor};

#[derive(Debug, Clone)]
pub struct RateLimit<K>
where
    K: KeyExtractor,
{
    pub rate_settings: ratelimiter::RateLimiterSetting,
    pub key_extractor: K,
}

impl<K> RateLimit<K>
where
    K: KeyExtractor,
{
    #[must_use]
    pub fn new(
        settings: ratelimiter::RateLimiterSetting,
        extractor: K,
    ) -> Result<Self, RateLimiterSettingError> {
        settings.validate()?;

        Ok(Self {
            key_extractor: extractor,
            rate_settings: settings,
        })
    }
}

impl<K> RateLimiter<K> for RateLimit<K>
where
    K: KeyExtractor,
{
    fn rate_limit_builder(
        &self,
    ) -> Result<
        tower_governor::governor::GovernorConfig<K, StateInformationMiddleware>,
        BuildRateLimitError,
    > {
        let key_extractor = self.clone().key_extractor;

        let governor_conf = GovernorConfigBuilder::default()
            .burst_size(self.rate_settings.burst_size)
            .per_second(self.rate_settings.per_second)
            .key_extractor(key_extractor)
            .use_headers()
            .finish()
            .ok_or(BuildRateLimitError)?;

        Ok(governor_conf)
    }
}
