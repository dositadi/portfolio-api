use axum::http::Request;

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

    pub fn key(self) -> String {
        format!("{}:{}", self.purpose, self.key)
    }
}

impl KeyExtractor for CustomKey {
    fn extract<T>(&self, req: &Request<T>) -> Result<Self::Key, tower_governor::GovernorError> {
        return Ok(self.key());
    }

    type Key = String;
}
