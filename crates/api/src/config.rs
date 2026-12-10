//! App configuration, read from environment variables with figment.
//!
//! - `APP_SERVER__PORT=9000` → `server.port` (`__` separates nested keys)
//! - `PORT` (set by Render) → `server.port`
//! - `DATABASE_URL` (also used by sqlx-cli) → `database.url`

use std::{
    net::{IpAddr, Ipv4Addr},
    num::{NonZeroU32, NonZeroU64},
    time::Duration,
};

use figment::{
    Figment,
    providers::{Env, Serialized},
};
use infrastructure::postgres::DatabaseSettings;
use serde::{Deserialize, Serialize};

/// Top-level config. Each field is one section.
#[derive(Debug, Deserialize)]
pub struct Config {
    #[serde(default)] // section missing -- use `ServerSettings::default()`
    pub server: ServerSettings,
    pub database: DatabaseSettings,
    #[serde(default)]
    pub log: LogSettings,
}

/// Where the HTTP server listens.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ServerSettings {
    pub host: IpAddr,
    pub port: u16,
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            host: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            port: 8080,
        }
    }
}

/// Log output format.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LogFormat {
    #[default]
    Text,
    Json,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct LogSettings {
    #[serde(default)]
    pub format: LogFormat,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)] // any missing field gets its value from `HttpSettings::default()`
pub struct HttpSettings {
    /// A request still running after this many seconds gets 503 `timeout`.
    pub request_timeout_secs: NonZeroU64,
    /// Larger request bodies get 413 `payload_too_large`.
    pub body_limits_bytes: usize,
    pub rate_limiting: RateLimitSettings,
}

impl Default for HttpSettings {
    fn default() -> Self {
        Self {
            request_timeout_secs: NonZeroU64::new(10).expect("value is not a zero"),
            body_limits_bytes: 1024 * 1024,
            rate_limiting: RateLimitSettings::default(),
        }
    }
}

impl HttpSettings {
    #[must_use]
    pub fn request_timeout(&self) -> Duration {
        Duration::from_secs(self.request_timeout_secs.get())
    }
}

/// Token bucket per client IP: a client may send `burst` requests at once,
/// then one more each `period_ms`. Over the limit → 429 `rate_limited`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct RateLimitSettings {
    pub period_ms: NonZeroU64,
    pub burst: NonZeroU32,
    /// Where the client's IP comes from. Only use a header behind a proxy that sets it.
    pub client_ip_source: ClientIpSource,
}

impl Default for RateLimitSettings {
    fn default() -> Self {
        Self {
            period_ms: NonZeroU64::new(1000).expect("value is not zero"),
            burst: NonZeroU32::new(10).expect("value is not zero"),
            client_ip_source: ClientIpSource::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")] // `APP_HTTP__RATE_LIMIT__CLIENT_IP_SOURCE=x_forwarded_for`
pub enum ClientIpSource {
    /// The TCP peer address. Right when clients connect directly (local dev).
    #[default]
    Peer,
    /// The **last** `X-Forwarded-For` entry: the address our own proxy (Render) saw.
    /// Earlier entries are whatever the client sent, so they're ignored.
    XForwardFor,
    /// `CF-Connecting-IP`, set by Cloudflare. Only safe if the origin accepts
    /// traffic from Cloudflare alone; otherwise anyone can fake it.
    CfConnectingIp,
}

impl Config {
    /// Merge providers in order; later ones override earlier ones.
    pub fn load() -> Result<Self, Box<figment::Error>> {
        Figment::new()
            .merge(Serialized::default("server", ServerSettings::default()))
            .merge(Env::prefixed("APP_").split("__"))
            .merge(Env::prefixed("PG_").split("__"))
            .extract()
            .map_err(Box::new) // figment's error is large; box it to keep `Result` small
    }
}
