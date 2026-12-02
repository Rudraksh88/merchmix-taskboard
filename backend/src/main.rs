use std::time::Duration;

use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use taskboard_api::{cache::Cache, config::Config, logging, AppState};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let config = Config::from_env()?;
    logging::init_tracing(config.log_format);

    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await
        .with_context(|| {
            format!(
                "cannot connect to {}",
                logging::redact_url(&config.database_url)
            )
        })?;
    sqlx::migrate!("./migrations")
        .run(&db)
        .await
        .context("running migrations")?;

    let cache = match &config.redis_url {
        Some(url) => match Cache::connect_redis(url).await {
            Ok(cache) => cache,
            Err(err) => {
                tracing::warn!(error = %err, "Redis unavailable; falling back to the in-memory cache");
                Cache::memory()
            }
        },
        None => Cache::memory(),
    };

    let addr = config.bind_addr;
    let state = AppState::new(config, db, cache);
    let app = taskboard_api::build_app(state.clone());

    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("cannot bind {addr}"))?;
    logging::print_banner(&state, listener.local_addr()?);
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    tracing::info!("shut down cleanly");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = terminate => {} }
}
