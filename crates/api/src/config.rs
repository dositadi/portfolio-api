//! App configuration, read from environment variables with figment.
//!
//! - `APP_SERVER__PORT=9000` → `server.port` (`__` separates nested keys)
//! - `PORT` (set by Render) → `server.port`
//! - `DATABASE_URL` (also used by sqlx-cli) → `database.url`

use std::net::{IpAddr, Ipv4Addr};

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

impl Config {
    /// Merge providers in order; later ones override earlier ones.
    pub fn load() -> Result<Self, Box<figment::Error>> {
        Figment::new()
            .merge(Serialized::default("server", ServerSettings::default()))
            .merge(Env::prefixed("APP_").split("__"))
            .merge(
                Env::raw()
                    .only(&["DATABASE_URL"])
                    .map(|_| "database_url".into()),
            )
            .extract()
            .map_err(Box::new) // figment's error is large; box it to keep `Result` small
    }
}
