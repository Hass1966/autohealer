pub mod known;
pub mod ollama;

use serde::Serialize;
use sqlx::PgPool;
use tracing::info;

use crate::checks::CheckResult;
use crate::config::Config;

#[derive(Debug, Clone, Serialize)]
pub struct FixOutcome {
    pub anomaly: String,
    pub fix_source: String,
    pub commands_run: Vec<String>,
    pub stdout: String,
    pub stderr: String,
    pub success: bool,
    pub duration_ms: i64,
}

/// Try to fix a failing check: Layer 2 (known fixes) first, then Layer 3 (Ollama) if enabled.
pub async fn attempt_fix(
    check: &CheckResult,
    _check_id: uuid::Uuid,
    config: &Config,
    pool: &PgPool,
) -> Option<FixOutcome> {
    let anomaly = check.anomaly_key()?;

    // Layer 2: Known fixes
    if let Some(outcome) = known::try_known_fix(&anomaly, check, config, pool).await {
        info!(
            anomaly = %anomaly,
            success = outcome.success,
            source = "known",
            "Known fix attempted"
        );
        return Some(outcome);
    }

    // Layer 3: Ollama LLM fix (if enabled)
    if config.ollama.enabled {
        if let Some(outcome) = ollama::try_ollama_fix(&anomaly, check, config).await {
            info!(
                anomaly = %anomaly,
                success = outcome.success,
                source = "ollama",
                "Ollama fix attempted"
            );
            return Some(outcome);
        }
    }

    None
}
