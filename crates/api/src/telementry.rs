use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Debug, Clone, Default, Copy, PartialEq, Eq)]
pub enum LogFormat {
    #[default]
    Text,
    Json,
}

impl LogFormat {
    pub fn parse(fmt: &str) -> Result<Self, ()> {
        match fmt {
            "text" => Ok(Self::Text),
            "json" => Ok(Self::Json),
            _ => Err(()),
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
