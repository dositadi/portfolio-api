use std::{
    num::{NonZeroU16, NonZeroU32, NonZeroU64, NonZeroUsize},
    time::Duration,
};

use application::ratelimiter::RateLimiterSetting;
use axum_client_ip::ClientIpSource;
use figment::{
    Figment,
    providers::{Env, Serialized},
};
use infrastructure::postgres::postgres::PostgresSettings;
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};

use crate::{
    HttpSettings,
    telementry::{InvalidLogFormat, LogFormat, TelementrySettings},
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
    client_ip_source: ClientIpSource,

    body_limit_bytes: NonZeroUsize,
    /// Requests one client can send at once before it's limited.
    rate_limit_burst: NonZeroU32,
    /// Seconds until a limited client gets one more request.
    rate_limit_refill_secs: NonZeroU64,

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
            .merge(Serialized::default("client_ip_source", "ConnectInfo"))
            .merge(Serialized::default("body_limit_bytes", 1 << 20)) // 1 MiB
            .merge(Serialized::default("rate_limit_burst", 10))
            .merge(Serialized::default("rate_limit_refill_secs", 1))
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
            ip_source: self.client_ip_source.clone(),
            body_limit: self.body_limit_bytes.get(),
            rate_limit: RateLimiterSetting {
                burst_size: self.rate_limit_burst.get(),
                // Despite its name, this is seconds per request, not requests per second.
                per_second: self.rate_limit_refill_secs.get(),
            },
        }
    }

    pub fn telementry(&self) -> Result<TelementrySettings, InvalidLogFormat> {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Defaults only. `Env` is left out on purpose so the machine's
    /// environment (and `.env`) can't change the result.
    fn defaults() -> AppSettings {
        AppSettings::extract(AppSettings::defaults()).expect("defaults are valid")
    }

    #[test]
    fn http_defaults() {
        let http = defaults().http();

        assert_eq!(http.port, 8081);
        assert_eq!(http.request_timeout, Duration::from_secs(10));
        assert_eq!(http.ip_source, ClientIpSource::ConnectInfo);
        assert_eq!(http.body_limit, 1_048_576);
        assert_eq!(http.rate_limit.burst_size, 10);
        assert_eq!(http.rate_limit.per_second, 1);
    }

    #[test]
    fn log_format_defaults_to_text() {
        let telementry = defaults().telementry().expect("valid log format");

        assert_eq!(telementry.log_format, LogFormat::Text);
    }

    #[test]
    fn postgres_defaults() {
        let pg = defaults().postgres();

        assert_eq!(pg.max_connection, 20);
        assert_eq!(pg.acquire_timeout, Duration::from_secs(3));
        assert_eq!(pg.idle_timeout, Duration::from_secs(5));
        assert_eq!(pg.max_lifetime, Duration::from_mins(30));
        assert!(pg.url.expose_secret().starts_with("postgres://"));
    }

    #[test]
    fn database_url_is_hidden_in_debug_output() {
        let settings = defaults();

        let debug = format!("{settings:?}");

        assert!(
            !debug.contains("portfolio:portfolio@"),
            "password leaked: {debug}"
        );
    }

    #[test]
    fn later_values_override_defaults() {
        let figment = AppSettings::defaults()
            .merge(Serialized::default("port", 9000))
            .merge(Serialized::default("request_timeout", "250ms"))
            .merge(Serialized::default("body_limit_bytes", 2_048))
            .merge(Serialized::default("rate_limit_burst", 50))
            .merge(Serialized::default("rate_limit_refill_secs", 5));

        let http = AppSettings::extract(figment)
            .expect("valid overrides")
            .http();

        assert_eq!(http.port, 9000);
        assert_eq!(http.request_timeout, Duration::from_millis(250));
        assert_eq!(http.body_limit, 2_048);
        assert_eq!(http.rate_limit.burst_size, 50);
        assert_eq!(http.rate_limit.per_second, 5);
    }

    #[test]
    fn zero_limits_are_startup_errors_that_name_the_setting() {
        for key in [
            "body_limit_bytes",
            "rate_limit_burst",
            "rate_limit_refill_secs",
        ] {
            let figment = AppSettings::defaults().merge(Serialized::default(key, 0));

            let err = AppSettings::extract(figment).expect_err(key).to_string();

            assert!(err.contains(key), "{key} isn't named in: {err}");
        }
    }

    #[test]
    fn invalid_values_are_startup_errors() {
        let base = AppSettings::defaults;
        let cases = [
            ("port 0", base().merge(Serialized::default("port", 0))),
            (
                "port 70000",
                base().merge(Serialized::default("port", 70_000)),
            ),
            (
                "request_timeout",
                base().merge(Serialized::default("request_timeout", "soon")),
            ),
            (
                "database_max_conn 0",
                base().merge(Serialized::default("database_max_conn", 0)),
            ),
            (
                "client_ip_source",
                base().merge(Serialized::default("client_ip_source", "Peer")),
            ),
        ];

        for (key, figment) in cases {
            let result = AppSettings::extract(figment);
            assert!(result.is_err(), "bad {key} should not load");
        }
    }

    #[test]
    fn unknown_log_format_is_rejected() {
        let figment = AppSettings::defaults().merge(Serialized::default("log_format", "yaml"));
        let settings = AppSettings::extract(figment).expect("any string loads");

        assert!(settings.telementry().is_err());
    }
}
