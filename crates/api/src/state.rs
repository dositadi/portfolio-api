use infrastructure::postgres::postgres::PostgresSettings;

use crate::config::AppSettings;

#[derive(Debug, Clone)]
pub struct AppState {
    pub postgres: PostgresSettings,
}

impl AppState {
    pub fn init(settings: AppSettings) -> Self {
        Self {
            postgres: settings.postgres(),
        }
    }
}
