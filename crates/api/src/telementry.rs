use serde::Deserialize;
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Debug, Clone, Default, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogFormat {
    #[default]
    Text,
    Json,
}

#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
#[error("invalid log format")]
pub struct InvalidLogFormat;

impl LogFormat {
    pub fn parse(fmt: &str) -> Result<Self, InvalidLogFormat> {
        match fmt {
            "text" => Ok(Self::Text),
            "json" => Ok(Self::Json),
            _ => Err(InvalidLogFormat),
        }
    }

    pub fn to_str(&self) -> &'static str {
        match self {
            LogFormat::Json => "json",
            LogFormat::Text => "text",
        }
    }
}

#[derive(Debug, Clone)]
pub struct TelementrySettings {
    pub log_format: LogFormat,
}

#[derive(Debug, Clone)]
pub struct Telementry;

impl Telementry {
    pub fn init(setting: TelementrySettings) {
        let filter = EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| EnvFilter::new("info,api=debug,tower_http=debug"));

        let tracing = tracing_subscriber::registry().with(filter);

        match setting.log_format {
            LogFormat::Json => {
                tracing.with(fmt::layer().json()).init();
            }
            LogFormat::Text => {
                tracing.with(fmt::layer()).init();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_formats() {
        assert_eq!(LogFormat::parse("text"), Ok(LogFormat::Text));
        assert_eq!(LogFormat::parse("json"), Ok(LogFormat::Json));
    }

    #[test]
    fn rejects_unknown_formats() {
        // Exact match only: no trimming, no case folding.
        for bad in ["", "JSON", " text", "yaml"] {
            assert_eq!(
                LogFormat::parse(bad),
                Err(InvalidLogFormat),
                "{bad:?} should be rejected"
            );
        }
    }

    #[test]
    fn to_str_round_trips_through_parse() {
        for format in [LogFormat::Text, LogFormat::Json] {
            assert_eq!(LogFormat::parse(format.to_str()), Ok(format));
        }
    }
}
