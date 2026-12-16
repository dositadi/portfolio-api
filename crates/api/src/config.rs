use std::{num::NonZeroU32, time::Duration};

use figment::{
    Figment,
    providers::{Env, Serialized},
};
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
    }

    pub fn from_env(figment: Figment) -> Figment {
        figment.merge(Env::raw())
    }

    pub fn extract(figment: Figment) -> Result<Self, FigmentError> {
        Ok(figment.extract().map_err(FigmentError::new)?)
    }

    pub fn http(&self) -> HttpSettings {
        HttpSettings { port: self.port, request_timeout: self.request_timeout.0 }
    }

    pub fn telementry(&self) -> Result<TelementrySettings, ()> {
        Ok(TelementrySettings {
            log_format: LogFormat::parse(self.log_format.as_str())?,
        })
    }
}
