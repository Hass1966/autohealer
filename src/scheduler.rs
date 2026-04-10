use chrono::Utc;
use sqlx::PgPool;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{error, info};
use uuid::Uuid;

use crate::api::SystemStatus;
use crate::checks::{self, CheckResult};
use crate::config::Config;
use crate::fixes;
use crate::notify;

pub async fn run_loop(
    config: Config,
    pool: PgPool,
    system_status: Arc<RwLock<SystemStatus>>,
) {
    let interval = std::time::Duration::from_secs(config.general.check_interval_secs);

    // Run first cycle immediately
    run_cycle(&config, &pool, &system_status).await;

    loop {
        tokio::time::sleep(interval).await;
        run_cycle(&config, &pool, &system_status).await;
    }
}

async fn run_cycle(
    config: &Config,
    pool: &PgPool,
    system_status: &Arc<RwLock<SystemStatus>>,
) {
    info!("Starting check cycle");
    let cycle_start = Utc::now();

    // 1. CHECK — Run all checks
    let results = checks::run_all_checks(config, pool).await;
    info!(total = results.len(), "Checks completed");

    // 2. PERSIST — Insert check results
    let check_ids = persist_checks(&results, pool).await;

    // 3. FIX — Attempt fixes for failing checks
    let mut fixes_applied = 0;
    for (i, check) in results.iter().enumerate() {
        if !check.is_failing() {
            continue;
        }

        let check_id = check_ids[i];
        let fix_outcome = fixes::attempt_fix(check, check_id, config, pool).await;

        if let Some(ref outcome) = fix_outcome {
            // Persist fix attempt
            let fix_id = persist_fix(check_id, outcome, pool).await;

            if outcome.success {
                fixes_applied += 1;
            }

            // 4. NOTIFY — Create alert for failures (even if fix was applied)
            if !outcome.success {
                notify::create_alert(
                    check,
                    check_id,
                    Some(outcome),
                    fix_id,
                    &config.general.alerts_dir,
                    pool,
                )
                .await;
            }
        } else {
            // No fix available — alert
            notify::create_alert(
                check,
                check_id,
                None,
                None,
                &config.general.alerts_dir,
                pool,
            )
            .await;
        }
    }

    // 5. UPDATE — Refresh in-memory system status
    let failing_checks = results.iter().filter(|r| r.is_failing()).count();

    let mut services = Vec::new();
    let mut data_checks = Vec::new();
    let mut resources = Vec::new();

    for r in &results {
        match r.check_type.as_str() {
            t if t.starts_with("service") => services.push(r.clone()),
            t if t.starts_with("data") => data_checks.push(r.clone()),
            t if t.starts_with("resource") => resources.push(r.clone()),
            _ => {}
        }
    }

    let mut status = system_status.write().await;
    *status = SystemStatus {
        last_check_at: Some(cycle_start.to_rfc3339()),
        services,
        data_checks,
        resources,
        total_checks: results.len(),
        failing_checks,
        fixes_applied,
    };

    info!(
        total = results.len(),
        failing = failing_checks,
        fixes = fixes_applied,
        "Check cycle complete"
    );
}

async fn persist_checks(results: &[CheckResult], pool: &PgPool) -> Vec<Uuid> {
    let mut ids = Vec::with_capacity(results.len());
    let now = Utc::now();

    for check in results {
        let id = Uuid::new_v4();
        if let Err(e) = sqlx::query(
            "INSERT INTO monitor_checks (id, check_name, check_type, status, severity, message, raw_value, checked_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(id)
        .bind(&check.name)
        .bind(&check.check_type)
        .bind(check.status.to_string())
        .bind(check.severity.to_string())
        .bind(&check.message)
        .bind(&check.raw_value)
        .bind(now)
        .execute(pool)
        .await
        {
            error!(error = %e, check = %check.name, "Failed to persist check result");
        }
        ids.push(id);
    }

    ids
}

async fn persist_fix(
    check_id: Uuid,
    outcome: &fixes::FixOutcome,
    pool: &PgPool,
) -> Option<Uuid> {
    let id = Uuid::new_v4();
    let outcome_str = if outcome.success { "success" } else { "failed" };

    if let Err(e) = sqlx::query(
        "INSERT INTO fix_attempts (id, check_id, anomaly, fix_source, commands_run, stdout, stderr, outcome, duration_ms) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(id)
    .bind(check_id)
    .bind(&outcome.anomaly)
    .bind(&outcome.fix_source)
    .bind(outcome.commands_run.join("\n"))
    .bind(&outcome.stdout)
    .bind(&outcome.stderr)
    .bind(outcome_str)
    .bind(outcome.duration_ms)
    .execute(pool)
    .await
    {
        error!(error = %e, "Failed to persist fix attempt");
        return None;
    }

    Some(id)
}
