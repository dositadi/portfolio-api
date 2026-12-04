//! Shared state handed to every handler.
use application::health::HealthService;
use infrastructure::postgres::PgPool;
use infrastructure::postgres::PgSystemRepository;

/// Everything handlers need. Cloned per request, so keep fields cheap to clone.
#[derive(Debug, Clone)]
pub struct AppState {
    pub health: HealthService<PgSystemRepository>,
}

impl AppState {
    /// Wire concrete adapters into the use cases (the only place that happens).
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self {
            health: HealthService::new(PgSystemRepository::new(pool)),
        }
    }
}
