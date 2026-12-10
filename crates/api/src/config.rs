//! App configuration, read from environment variables with figment.
//!
//! - `APP_SERVER__PORT=9000` → `server.port` (`__` separates nested keys)
//! - `PORT` (set by Render) → `server.port`
//! - `DATABASE_URL` (also used by sqlx-cli) → `database.url`

use std::{
    net::{IpAddr, Ipv4Addr},
    num::NonZeroU32,
    time::Duration,
};

use figment::{
    Figment,
    providers::{Env, Serialized},
};
use infrastructure::postgres::DatabaseSettings;
use serde::{Deserialize, Serialize};
/// Where the HTTP server listens.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ServerSettings {
    pub host: IpAddr,
    pub port: u16,
}

/// Log output format.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LogFormat {
    #[default]
    Text,
    Json,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LogSettings {
    pub format: LogFormat,
}

/// Top-level config. Each field is one section.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Config {
    // Server settings
    pub host: IpAddr,
    pub port: u16,

    // Log Setting
    pub log_format: LogFormat,

    // rate limit setting
    #[serde(with = "humantime_serde")]
    pub period_ms: Duration,
    pub burst: NonZeroU32,

    // Http settings
    #[serde(with = "humantime_serde")]
    pub request_timeout_secs: Duration,
    pub body_limits_bytes: usize,
}

impl Config {
    fn default() -> Figment {
        Figment::new()
            .merge(Serialized::default(
                "HOST",
                IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            ))
            .merge(Serialized::default("PORT", 8081))
            .merge(Serialized::default("LOG_FORMAT", LogFormat::default()))
            .merge(Serialized::default(
                "PERIOD_MS",
                Duration::from_millis(1000),
            ))
            .merge(Serialized::default(
                "BURST",
                NonZeroU32::new(5).expect("burst is positive"),
            ))
            .merge(Serialized::default(
                "REQUEST_TIMEOUT_SECS",
                Duration::from_secs(3),
            ))
            .merge(Serialized::default(
                "BODY_LIMITS_BYTES",
                (1024 * 1024).into(),
            ))
    }

    fn from_env(figment: &Figment) -> Result<Self, Box<figment::Error>> {
        Figment::new().extract().map_err(Box::new)
    }

    pub fn load() -> Result<Self, Box<figment::Error>> {
        Self::from_env(&Self::default().merge(Env::raw()))
    }

    #[must_use]
    pub fn http(&self) -> HttpSettings {
        HttpSettings {
            request_timeout_secs: self.request_timeout_secs,
            body_limits_bytes: self.body_limits_bytes,
            rate_limiting: RateLimitSettings {
                period_ms: self.period_ms,
                burst: self.burst,
                client_ip_source: ClientIpSource::default(),
            },
        }
    }

    #[must_use]
    pub fn rate_limit(&self) -> RateLimitSettings {
        RateLimitSettings {
            period_ms: self.period_ms,
            burst: self.burst,
            client_ip_source: ClientIpSource::default(),
        }
    }

    #[must_use]
    pub fn log(&self) -> LogSettings {
        LogSettings {
            format: self.log_format,
        }
    }

    #[must_use]
    pub fn server(&self) -> ServerSettings {
        ServerSettings {
            host: self.host,
            port: self.port,
        }
    }
}
