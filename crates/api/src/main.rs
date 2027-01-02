use std::{
    net::{Ipv4Addr, SocketAddr},
    time::Duration,
};

use anyhow::Context;
use api::{
    config::AppSettings,
    middleware::{client_rate_limiter, forget_idle_clients},
    routes::{app, routes::routes},
    state::AppState,
    telementry,
};
use infrastructure::postgres::{Postgres, postgres::migrate};
use tokio::{
    net::TcpListener,
    signal::{self, unix::SignalKind},
};
use tracing::info;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    let settings = AppSettings::extract(AppSettings::from_env(AppSettings::defaults()))
        .context("invalid application config")?;

    telementry::Telementry::init(settings.telementry().context("invalid telementry config")?);

    let postgres = Postgres::new(settings.postgres()).context("failed to connect to pgpool")?;
    info!("Postgres pool connected ");

    let versions = migrate(&postgres.get_pool())
        .await
        .context("migration failed")?;
    info!(
        "Migrations is successful up to {:?}",
        versions.iter().next_back().cloned()
    );

    let limiter = client_rate_limiter(&settings.http()).context("invalid rate limit")?;
    
    tokio::spawn(forget_idle_clients(
        limiter.clone(),
        Duration::from_secs(60),
    ));

    let app = app(
        AppState::init(postgres.get_pool()),
        routes(),
        settings.http(),
        limiter,
    );

    let listener = TcpListener::bind(format!(
        "{}:{}",
        Ipv4Addr::UNSPECIFIED.to_string(),
        settings.http().port
    ))
    .await
    .context("failed to bind path to tcp listner")?;

    info!(
        "Server started and listening at path: {}",
        format!(
            "{}:{}",
            Ipv4Addr::UNSPECIFIED.to_string(),
            settings.http().port
        )
    );

    // `ConnectInfo` gives each request the client's address; the rate limiter needs it.
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(graceful_shutdown())
    .await
    .context("axum serve http setup failed")?;

    postgres.close().await;
    Ok(())
}

async fn graceful_shutdown() {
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

    info!("Server shutdown gracefully")
}
