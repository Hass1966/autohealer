use chrono::Utc;
use sqlx::PgPool;
use std::time::Instant;
use tokio::process::Command;
use tracing::{info, warn};

use super::FixOutcome;
use crate::checks::CheckResult;
use crate::config::Config;

pub async fn try_known_fix(
    anomaly: &str,
    check: &CheckResult,
    config: &Config,
    pool: &PgPool,
) -> Option<FixOutcome> {
    // Find matching known fix config
    let fix_config = config
        .known_fixes
        .iter()
        .find(|f| f.anomaly == anomaly)?;

    // Check cooldown: was this fix run recently?
    if is_on_cooldown(anomaly, fix_config.cooldown_secs, pool).await {
        info!(anomaly = %anomaly, "Known fix on cooldown, skipping");
        return None;
    }

    let start = Instant::now();
    let mut all_stdout = String::new();
    let mut all_stderr = String::new();
    let mut all_commands = Vec::new();
    let mut success = true;

    for cmd_template in &fix_config.commands {
        // Template substitution
        let cmd = substitute_template(cmd_template, check);
        all_commands.push(cmd.clone());

        info!(command = %cmd, anomaly = %anomaly, "Running known fix command");

        match Command::new("bash").args(["-c", &cmd]).output().await {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();

                if !stdout.is_empty() {
                    all_stdout.push_str(&stdout);
                    all_stdout.push('\n');
                }
                if !stderr.is_empty() {
                    all_stderr.push_str(&stderr);
                    all_stderr.push('\n');
                }

                if !output.status.success() {
                    warn!(
                        command = %cmd,
                        exit_code = ?output.status.code(),
                        "Fix command failed"
                    );
                    success = false;
                    break;
                }
            }
            Err(e) => {
                warn!(command = %cmd, error = %e, "Failed to execute fix command");
                all_stderr.push_str(&format!("exec error: {}\n", e));
                success = false;
                break;
            }
        }
    }

    let duration_ms = start.elapsed().as_millis() as i64;

    // If there's a verify command, run it
    if success {
        if let Some(verify) = &fix_config.verify_command {
            let verify_cmd = substitute_template(verify, check);
            match Command::new("bash")
                .args(["-c", &verify_cmd])
                .output()
                .await
            {
                Ok(output) => {
                    if !output.status.success() {
                        success = false;
                        all_stderr
                            .push_str("Verification failed after fix\n");
                    }
                }
                Err(e) => {
                    warn!(error = %e, "Verification command failed");
                    success = false;
                }
            }
        }
    }

    Some(FixOutcome {
        anomaly: anomaly.to_string(),
        fix_source: "known".to_string(),
        commands_run: all_commands,
        stdout: all_stdout,
        stderr: all_stderr,
        success,
        duration_ms,
    })
}

fn substitute_template(template: &str, check: &CheckResult) -> String {
    let mut result = template.to_string();
    for (key, value) in &check.context {
        result = result.replace(&format!("{{{}}}", key), value);
    }
    result
}

async fn is_on_cooldown(anomaly: &str, cooldown_secs: i64, pool: &PgPool) -> bool {
    let cutoff = Utc::now() - chrono::Duration::seconds(cooldown_secs);

    let count: Option<i64> = sqlx::query_scalar(
        "SELECT COUNT(*) FROM fix_attempts WHERE anomaly = $1 AND attempted_at > $2",
    )
    .bind(anomaly)
    .bind(cutoff)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten();

    count.unwrap_or(0) > 0
}
