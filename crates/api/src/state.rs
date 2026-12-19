use application::beatrate::HealthService;
use infrastructure::postgres::system_repository::PgSytemRepository;
use sqlx::PgPool;

#[derive(Debug, Clone)]
pub struct AppState {
    pub postgres: HealthService<PgSytemRepository>,
}

impl AppState {
    pub fn init(pool: PgPool) -> Self {
        Self {
            postgres: HealthService::new(PgSytemRepository::new(pool)),
        }
    }
}
