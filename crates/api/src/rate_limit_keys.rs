use std::net::{IpAddr, SocketAddr};

use axum::{extract::ConnectInfo, http::Request};
use axum_client_ip::ClientIpSource;
use tower_governor::{GovernorError, key_extractor::KeyExtractor};

// Used for generating custom keys, either by ID or whatever
#[derive(Debug, Clone)]
pub struct CustomKey {
    purpose: String,
    key: String,
}

impl CustomKey {
    #[must_use]
    pub fn new(key: &str, purpose: &str) -> Self {
        Self {
            purpose: purpose.to_owned(),
            key: key.to_owned(),
        }
    }

    pub fn key(&self) -> String {
        format!("{}:{}", self.purpose, self.key)
    }
}

impl KeyExtractor for CustomKey {
    fn extract<T>(&self, _: &Request<T>) -> Result<Self::Key, tower_governor::GovernorError> {
        return Ok(self.key());
    }

    type Key = String;

    fn name(&self) -> &'static str {
        "custom_key"
    }
}

#[derive(Debug, Clone)]
pub struct Ip(pub ClientIpSource);

impl Ip {
    #[must_use]
    pub fn new(source: ClientIpSource) -> Self {
        Self(source)
    }
}

impl KeyExtractor for Ip {
    fn extract<T>(&self, req: &Request<T>) -> Result<Self::Key, tower_governor::GovernorError> {
        let headers = req.headers();

        let ip = match self.0 {
            ClientIpSource::CfConnectingIp => client_ip::cf_connecting_ip(headers)
                .map_err(|_| GovernorError::UnableToExtractKey)?,
            ClientIpSource::CloudFrontViewerAddress => {
                client_ip::cloudfront_viewer_address(headers)
                    .map_err(|_| GovernorError::UnableToExtractKey)?
            }
            ClientIpSource::FlyClientIp => {
                client_ip::fly_client_ip(headers).map_err(|_| GovernorError::UnableToExtractKey)?
            }
            ClientIpSource::RightmostXForwardedFor => client_ip::rightmost_x_forwarded_for(headers)
                .map_err(|_| GovernorError::UnableToExtractKey)?,
            ClientIpSource::TrueClientIp => {
                client_ip::true_client_ip(headers).map_err(|_| GovernorError::UnableToExtractKey)?
            }
            ClientIpSource::XEnvoyExternalAddress => {
                client_ip::x_envoy_external_address(headers)
                    .map_err(|_| GovernorError::UnableToExtractKey)?
            }
            ClientIpSource::XRealIp => {
                client_ip::x_real_ip(headers).map_err(|_| GovernorError::UnableToExtractKey)?
            }
            ClientIpSource::ConnectInfo => req
                .extensions()
                .get::<ConnectInfo<SocketAddr>>()
                .map(|ConnectInfo(info)| info.ip())
                .ok_or(GovernorError::UnableToExtractKey)?,
            // A source this crate doesn't know yet. Failing is safer than using the
            // peer address, which behind a proxy is the same for every client.
            _ => return Err(GovernorError::UnableToExtractKey),
        };

        Ok(ip)
    }
    type Key = IpAddr;

    fn name(&self) -> &'static str {
        "ip"
    }
}
