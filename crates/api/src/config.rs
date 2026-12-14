use std::num::NonZeroU32;

use figment::{
    Figment,
    providers::{Env, Serialized},
};
use serde::{Deserialize, Serialize};

use crate::{HttpSettings, LogFormat};

type FigmentError = Box<figment::Error>;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AppSettings {
    port: NonZeroU32,
    log_format: LogFormat,
}

impl AppSettings {
    pub fn defaults() -> Figment {
        Figment::new()
            .merge(Serialized::default("port", 8080))
            .merge(Serialized::default("log_format", 8081))
    }

    pub fn from_env(figment: Figment) -> Figment {
        figment.merge(Env::raw())
    }

    pub fn extract(figment: Figment) -> Result<Self, FigmentError> {
        Ok(figment.extract().map_err(FigmentError::new)?)
    }

    pub fn http(&self) -> HttpSettings {
        HttpSettings {
            log_format: self.log_format,
            port: self.port,
        }
    }
}
