use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct MonitorCheck {
    pub id: Uuid,
    pub check_name: String,
    pub check_type: String,
    pub status: String,
    pub severity: String,
    pub message: String,
    pub raw_value: Option<String>,
    pub checked_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct FixAttempt {
    pub id: Uuid,
    pub check_id: Uuid,
    pub anomaly: String,
    pub fix_source: String,
    pub commands_run: String,
    pub stdout: String,
    pub stderr: String,
    pub outcome: String,
    pub duration_ms: i64,
    pub attempted_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Alert {
    pub id: Uuid,
    pub check_id: Option<Uuid>,
    pub fix_attempt_id: Option<Uuid>,
    pub severity: String,
    pub title: String,
    pub message: String,
    pub acknowledged: bool,
    pub created_at: DateTime<Utc>,
}
