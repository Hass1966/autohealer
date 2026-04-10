use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use tracing::info;

use crate::config::DatabaseConfig;

pub async fn init_pool(config: &DatabaseConfig) -> anyhow::Result<PgPool> {
    let database_url = std::env::var(&config.url_env)
        .map_err(|_| anyhow::anyhow!("Environment variable {} not set", config.url_env))?;

    let pool = PgPoolOptions::new()
        .max_connections(config.max_connections)
        .connect(&database_url)
        .await?;

    info!("Connected to database");
    run_migrations(&pool).await?;
    Ok(pool)
}

async fn run_migrations(pool: &PgPool) -> anyhow::Result<()> {
    let migrations: &[(&str, &str)] = &[
        (
            "001_monitor_checks",
            include_str!("../migrations/001_monitor_checks.sql"),
        ),
        (
            "002_fix_attempts",
            include_str!("../migrations/002_fix_attempts.sql"),
        ),
        ("003_alerts", include_str!("../migrations/003_alerts.sql")),
    ];

    for (name, sql) in migrations {
        info!(migration = name, "Running migration");
        sqlx::query(sql).execute(pool).await?;
    }

    info!("All migrations complete");
    Ok(())
}
