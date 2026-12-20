use std::net::Ipv4Addr;

use anyhow::Ok;
use api::{
    config::AppSettings,
    routes::{app, routes::routes},
    state::AppState,
    telementry,
};
use infrastructure::postgres::Postgres;
use tokio::{
    net::TcpListener,
    signal::{self, unix::SignalKind},
};
use tracing::info;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    let settings = AppSettings::extract(AppSettings::from_env(AppSettings::defaults()))?;

    telementry::Telementry::init(settings.telementry().expect("config error"));

    info!("telementry mounted");

    let postgres = Postgres::new(settings.postgres())?;

    let app = app(
        AppState::init(postgres.get_pool()),
        routes(),
        settings.http(),
    )
    .await;

    let listener = TcpListener::bind(format!(
        "{}:{}",
        Ipv4Addr::UNSPECIFIED.to_string(),
        settings.http().port
    ))
    .await?;

    axum::serve(listener, app.into_make_service())
        .with_graceful_shutdown(graceful_shutdown(postgres))
        .await?;
    Ok(())
}

async fn graceful_shutdown(postgres: Postgres) {
    let ctrl_c = || async {
        signal::ctrl_c()
            .await
            .expect("failed to install ctrl+c handler")
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(SignalKind::terminate())
            .expect("failed to install terminate signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c() => {},
        _ = terminate => {}
    }

    postgres.close().await;

    info!("Server shutdown gracefully")
}
