use std::time::Duration;

pub mod config;
pub mod errors;
pub mod middleware;
pub mod routes;
pub mod state;
pub mod telementry;

#[derive(Debug)]
pub struct HttpSettings {
    pub port: u16,
    pub request_timeout: Duration,
}
