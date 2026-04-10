use chrono::Utc;
use sqlx::PgPool;
use std::path::Path;
use tracing::{info, warn};
use uuid::Uuid;

use crate::checks::CheckResult;
use crate::fixes::FixOutcome;

pub async fn create_alert(
    check: &CheckResult,
    check_id: Uuid,
    fix_outcome: Option<&FixOutcome>,
    fix_attempt_id: Option<Uuid>,
    alerts_dir: &str,
    pool: &PgPool,
) {
    let title = format!("[{}] {}", check.severity, check.name);
    let message = if let Some(fix) = fix_outcome {
        if fix.success {
            format!(
                "{}\nFix applied ({}): {}",
                check.message,
                fix.fix_source,
                fix.commands_run.join("; ")
            )
        } else {
            format!(
                "{}\nFix FAILED ({}): {}\nstderr: {}",
                check.message,
                fix.fix_source,
                fix.commands_run.join("; "),
                fix.stderr.chars().take(500).collect::<String>()
            )
        }
    } else {
        format!("{}\nNo fix available", check.message)
    };

    // Insert into DB
    let alert_id = Uuid::new_v4();
    if let Err(e) = sqlx::query(
        "INSERT INTO alerts (id, check_id, fix_attempt_id, severity, title, message) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(alert_id)
    .bind(check_id)
    .bind(fix_attempt_id)
    .bind(check.severity.to_string())
    .bind(&title)
    .bind(&message)
    .execute(pool)
    .await
    {
        warn!(error = %e, "Failed to insert alert into DB");
    }

    // Write JSON file to alerts directory
    write_alert_file(alert_id, &title, &message, &check.severity.to_string(), alerts_dir).await;

    info!(alert_id = %alert_id, title = %title, "Alert created");
}

async fn write_alert_file(
    alert_id: Uuid,
    title: &str,
    message: &str,
    severity: &str,
    alerts_dir: &str,
) {
    let dir = Path::new(alerts_dir);
    if let Err(e) = tokio::fs::create_dir_all(dir).await {
        warn!(error = %e, path = %alerts_dir, "Failed to create alerts directory");
        return;
    }

    let filename = format!(
        "{}_{}.json",
        Utc::now().format("%Y%m%d_%H%M%S"),
        &alert_id.to_string()[..8]
    );
    let filepath = dir.join(filename);

    let alert_json = serde_json::json!({
        "id": alert_id,
        "title": title,
        "message": message,
        "severity": severity,
        "timestamp": Utc::now().to_rfc3339(),
    });

    match serde_json::to_string_pretty(&alert_json) {
        Ok(content) => {
            if let Err(e) = tokio::fs::write(&filepath, content).await {
                warn!(error = %e, path = %filepath.display(), "Failed to write alert file");
            }
        }
        Err(e) => {
            warn!(error = %e, "Failed to serialize alert JSON");
        }
    }
}
