use axum::{
    extract::{Query, State},
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::cors::CorsLayer;

use crate::checks::CheckResult;
use crate::error::AppError;
use crate::models::{Alert, FixAttempt, MonitorCheck};

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub system_status: Arc<RwLock<SystemStatus>>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SystemStatus {
    pub last_check_at: Option<String>,
    pub services: Vec<CheckResult>,
    pub data_checks: Vec<CheckResult>,
    pub resources: Vec<CheckResult>,
    pub total_checks: usize,
    pub failing_checks: usize,
    pub fixes_applied: usize,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/api/status", get(get_status))
        .route("/api/alerts", get(get_alerts))
        .route("/api/checks/latest", get(get_latest_checks))
        .route("/api/fixes/recent", get(get_recent_fixes))
        .layer(CorsLayer::permissive())
        .with_state(state)
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "version": "0.1.0"
    }))
}

async fn get_status(State(state): State<AppState>) -> Json<SystemStatus> {
    let status = state.system_status.read().await;
    Json(status.clone())
}

#[derive(Deserialize)]
pub struct AlertsQuery {
    pub limit: Option<i64>,
    pub severity: Option<String>,
}

async fn get_alerts(
    State(state): State<AppState>,
    Query(params): Query<AlertsQuery>,
) -> Result<Json<Vec<Alert>>, AppError> {
    let limit = params.limit.unwrap_or(50);

    let alerts = if let Some(severity) = &params.severity {
        sqlx::query_as::<_, Alert>(
            "SELECT * FROM alerts WHERE severity = $1 ORDER BY created_at DESC LIMIT $2",
        )
        .bind(severity)
        .bind(limit)
        .fetch_all(&state.pool)
        .await?
    } else {
        sqlx::query_as::<_, Alert>("SELECT * FROM alerts ORDER BY created_at DESC LIMIT $1")
            .bind(limit)
            .fetch_all(&state.pool)
            .await?
    };

    Ok(Json(alerts))
}

async fn get_latest_checks(
    State(state): State<AppState>,
) -> Result<Json<Vec<MonitorCheck>>, AppError> {
    // Get the most recent check cycle (all checks from the latest checked_at)
    let checks = sqlx::query_as::<_, MonitorCheck>(
        "SELECT * FROM monitor_checks \
         WHERE checked_at = (SELECT MAX(checked_at) FROM monitor_checks) \
         ORDER BY check_name",
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(checks))
}

#[derive(Deserialize)]
pub struct FixesQuery {
    pub limit: Option<i64>,
}

async fn get_recent_fixes(
    State(state): State<AppState>,
    Query(params): Query<FixesQuery>,
) -> Result<Json<Vec<FixAttempt>>, AppError> {
    let limit = params.limit.unwrap_or(20);

    let fixes = sqlx::query_as::<_, FixAttempt>(
        "SELECT * FROM fix_attempts ORDER BY attempted_at DESC LIMIT $1",
    )
    .bind(limit)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(fixes))
}
