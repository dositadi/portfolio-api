use std::{num::NonZeroU32, time::Duration};

pub mod config;
pub mod errors;
pub mod routes;
pub mod state;
pub mod telementry;
pub mod middleware;

#[derive(Debug)]
pub struct HttpSettings {
    pub port: NonZeroU32,
    pub request_timeout: Duration,
}
