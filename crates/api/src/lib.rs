use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

pub mod config;
pub mod routes;

#[derive(Debug, Clone, Default, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum LogFormat {
    #[default]
    Text,
    Json,
}

pub struct HttpSettings {
    pub log_format: LogFormat,
    pub port: NonZeroU32,
}
