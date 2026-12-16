use std::{num::NonZeroU32, time::Duration};

use figment::{
    Figment,
    providers::{Env, Serialized},
};
use infrastructure::postgres::postgres::PostgresSettings;
use secrecy::SecretString;
use serde::Deserialize;

use crate::{
    HttpSettings,
    telementry::{LogFormat, TelementrySettings},
};

type FigmentError = Box<figment::Error>;

#[derive(Debug, Deserialize)]
struct HumanDuration(#[serde(with = "humantime_serde")] Duration);

#[derive(Debug, Deserialize)]
pub struct AppSettings {
    port: NonZeroU32,
    request_timeout: HumanDuration,
    log_format: String,

    postgres_max_conn: NonZeroU32,
    postgres_url: String,
    postgres_acquire_timeout: HumanDuration,
    postgres_idle_timeout: HumanDuration,
    postgres_max_lifetime: HumanDuration,
}

impl AppSettings {
    pub fn defaults() -> Figment {
        Figment::new()
            .merge(Serialized::default(
                "port",
                NonZeroU32::new(8080).expect("port is positive"),
            ))
            .merge(Serialized::default("log_format", 8081))
            .merge(Serialized::default(
                "request_timeout",
                Duration::from_secs(2),
            ))
            .merge(Serialized::default(
                "postgres_url",
                "postgres://portfolio:portfolio@postgres/portfolio".to_owned(),
            ))
            .merge(Serialized::default(
                "postgres_max_conn",
                NonZeroU32::new(20).expect("value is not zero"),
            ))
            .merge(Serialized::default("postgres_acquire_timeout", "3s"))
            .merge(Serialized::default("postgres_idle_timeout", "5s"))
            .merge(Serialized::default("postgres_max_lifetime", "30m"))
    }

    pub fn from_env(figment: Figment) -> Figment {
        figment.merge(Env::raw())
    }

    pub fn extract(figment: Figment) -> Result<Self, FigmentError> {
        Ok(figment.extract().map_err(FigmentError::new)?)
    }

    pub fn http(&self) -> HttpSettings {
        HttpSettings {
            port: self.port,
            request_timeout: self.request_timeout.0,
        }
    }

    pub fn telementry(&self) -> Result<TelementrySettings, ()> {
        Ok(TelementrySettings {
            log_format: LogFormat::parse(self.log_format.as_str())?,
        })
    }

    pub fn postgres(&self) -> PostgresSettings {
        PostgresSettings {
            url: SecretString::new(self.postgres_url.as_str().into()),
            max_connection: self.postgres_max_conn.get(),
            acquire_timeout: self.postgres_acquire_timeout.0,
            idle_timeout: self.postgres_idle_timeout.0,
            max_lifetime: self.postgres_max_lifetime.0,
        }
    }
}
