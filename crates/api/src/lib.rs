use std::time::Duration;

use application::ratelimiter::RateLimiterSetting;
use axum_client_ip::ClientIpSource;

pub mod config;
pub mod rate_limit_keys;
pub mod errors;
pub mod middleware;
pub mod openapi;
pub mod routes;
pub mod state;
pub mod telementry;
pub mod extract;

#[derive(Debug)]
pub struct HttpSettings {
    pub port: u16,
    pub request_timeout: Duration,
    pub ip_source: ClientIpSource,
    /// Largest request body in bytes. A route can set its own limit.
    pub body_limit: usize,
    pub rate_limit: RateLimiterSetting,
}
