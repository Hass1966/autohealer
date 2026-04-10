mod api;
mod checks;
mod config;
mod db;
mod error;
mod fixes;
mod models;
mod notify;
mod scheduler;

use std::path::Path;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::info;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load .env
    dotenvy::dotenv().ok();

    // Init tracing
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "autohealer=info".into()),
        )
        .init();

    info!("AutoHealer v0.1.0 starting");

    // Load config
    let config_path = std::env::var("AUTOHEALER_CONFIG")
        .unwrap_or_else(|_| "config.toml".to_string());
    let config = config::Config::load(Path::new(&config_path))?;
    info!(config_path = %config_path, "Config loaded");

    // Init database
    let pool = db::init_pool(&config.database).await?;

    // Shared system status
    let system_status = Arc::new(RwLock::new(api::SystemStatus::default()));

    // Build API
    let app_state = api::AppState {
        pool: pool.clone(),
        system_status: system_status.clone(),
    };
    let app = api::router(app_state);

    // Spawn scheduler
    let scheduler_config = config.clone();
    let scheduler_pool = pool.clone();
    let scheduler_status = system_status.clone();
    tokio::spawn(async move {
        scheduler::run_loop(scheduler_config, scheduler_pool, scheduler_status).await;
    });

    // Start HTTP server
    let addr = format!("0.0.0.0:{}", config.general.api_port);
    info!(addr = %addr, "API server starting");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
