//! Binary entry point: config → logging → database → server.

use std::net::SocketAddr;

use anyhow::{Context, Result};
use api::{config::Config, state::AppState, telementry};
use infrastructure::postgres;
use tokio::{net::TcpListener, signal};

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok(); // load `.env` if present (local dev only); ignore if missing

    let config = Config::load().context("invalid configuration")?;

    telementry::init(config.log.format);

    let pool = postgres::connect(&config.database).context("database settings")?;
    postgres::migrate(&pool)
        .await
        .context("running migrations failed")?;

    let app = api::app(AppState::new(pool));

    let addr = SocketAddr::new(config.server.host, config.server.port);

    let listener = TcpListener::bind(addr).await.context("can't bind {addr}")?;

    tracing::info!(%addr, "listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;

    Ok(())
}

/// Resolve when Ctrl+C or SIGTERM (what Render/Docker send on stop) arrives.
async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c().await.ok();
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) = signal::unix::signal(signal::unix::SignalKind::terminate()) {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {}
    }
    tracing::info!("shutting down")
}
