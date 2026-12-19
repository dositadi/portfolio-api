use std::{
    num::{NonZeroU16, NonZeroU32},
    time::Duration,
};

use figment::{
    Figment,
    providers::{Env, Serialized},
};
use infrastructure::postgres::postgres::PostgresSettings;
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};

use crate::{
    HttpSettings,
    telementry::{LogFormat, TelementrySettings},
};

type FigmentError = Box<figment::Error>;

#[derive(Debug, Deserialize)]
struct HumanDuration(#[serde(with = "humantime_serde")] Duration);

#[derive(Debug)]
struct SerializableSecretString(SecretString);

impl Serialize for SerializableSecretString {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self.0.expose_secret())
    }
}

#[derive(Debug, Deserialize)]
pub struct AppSettings {
    port: NonZeroU16,
    request_timeout: HumanDuration,
    log_format: String,

    database_max_conn: NonZeroU32,
    #[serde(serialize_with = "serialize_secret_string")]
    database_url: SecretString,
    database_acquire_timeout: HumanDuration,
    database_idle_timeout: HumanDuration,
    database_max_lifetime: HumanDuration,
}

impl AppSettings {
    pub fn defaults() -> Figment {
        Figment::new()
            .merge(Serialized::default(
                "port",
                NonZeroU16::new(8081).expect("port is positive"),
            ))
            .merge(Serialized::default("log_format", "text"))
            .merge(Serialized::default("request_timeout", "10s"))
            .merge(Serialized::default(
                "database_url",
                SerializableSecretString(SecretString::new(
                    "postgres://portfolio:portfolio@db:5433/portfolio".into(),
                )),
            ))
            .merge(Serialized::default(
                "database_max_conn",
                NonZeroU32::new(20).expect("value is not zero"),
            ))
            .merge(Serialized::default("database_acquire_timeout", "3s"))
            .merge(Serialized::default("database_idle_timeout", "5s"))
            .merge(Serialized::default("database_max_lifetime", "30m"))
    }

    pub fn from_env(figment: Figment) -> Figment {
        figment.merge(Env::raw())
    }

    pub fn extract(figment: Figment) -> Result<Self, FigmentError> {
        Ok(figment.extract().map_err(FigmentError::new)?)
    }

    pub fn http(&self) -> HttpSettings {
        HttpSettings {
            port: self.port.get(),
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
            url: SecretString::new(self.database_url.expose_secret().into()),
            max_connection: self.database_max_conn.get(),
            acquire_timeout: self.database_acquire_timeout.0,
            idle_timeout: self.database_idle_timeout.0,
            max_lifetime: self.database_max_lifetime.0,
        }
    }
}
