use std::time::Instant;
use tracing::{info, warn};

use super::FixOutcome;
use crate::checks::CheckResult;
use crate::config::Config;

/// Layer 3: Use Ollama LLM to diagnose and suggest fixes.
/// This is opt-in via config.ollama.enabled.
pub async fn try_ollama_fix(
    anomaly: &str,
    check: &CheckResult,
    config: &Config,
) -> Option<FixOutcome> {
    let start = Instant::now();

    // Gather evidence
    let evidence = gather_evidence(check).await;

    // Build prompt
    let prompt = format!(
        "You are a Linux system administrator. A monitoring check has detected an issue.\n\n\
         Anomaly: {anomaly}\n\
         Check: {name}\n\
         Type: {check_type}\n\
         Message: {message}\n\
         Raw value: {raw_value}\n\n\
         System evidence:\n{evidence}\n\n\
         Respond with ONLY a JSON object containing:\n\
         - \"diagnosis\": brief explanation of the issue\n\
         - \"commands\": array of shell commands to fix the issue\n\
         - \"confidence\": number 0-100 indicating confidence\n\n\
         Only suggest safe, non-destructive commands. Do not suggest rebooting.",
        name = check.name,
        check_type = check.check_type,
        message = check.message,
        raw_value = check.raw_value.as_deref().unwrap_or("N/A"),
    );

    // Call Ollama
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            warn!(error = %e, "Failed to create HTTP client for Ollama");
            return None;
        }
    };

    let body = serde_json::json!({
        "model": config.ollama.model,
        "prompt": prompt,
        "stream": false,
        "format": "json",
    });

    let url = format!("{}/api/generate", config.ollama.url);

    let response = match client.post(&url).json(&body).send().await {
        Ok(r) => r,
        Err(e) => {
            warn!(error = %e, "Ollama request failed");
            return None;
        }
    };

    let response_json: serde_json::Value = match response.json().await {
        Ok(j) => j,
        Err(e) => {
            warn!(error = %e, "Failed to parse Ollama response");
            return None;
        }
    };

    let llm_text = response_json
        .get("response")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    // Parse LLM response
    let llm_response: serde_json::Value = match serde_json::from_str(llm_text) {
        Ok(v) => v,
        Err(e) => {
            warn!(error = %e, response = %llm_text, "Failed to parse LLM JSON");
            return None;
        }
    };

    let confidence = llm_response
        .get("confidence")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    // Only execute if confidence is high enough
    if confidence < 60 {
        info!(confidence = confidence, "LLM confidence too low, skipping fix");
        return None;
    }

    let commands: Vec<String> = llm_response
        .get("commands")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    if commands.is_empty() {
        info!("LLM suggested no commands");
        return None;
    }

    let diagnosis = llm_response
        .get("diagnosis")
        .and_then(|v| v.as_str())
        .unwrap_or("No diagnosis provided");

    info!(
        diagnosis = %diagnosis,
        confidence = confidence,
        num_commands = commands.len(),
        "LLM fix suggestion"
    );

    // Execute commands
    let mut all_stdout = format!("Diagnosis: {}\nConfidence: {}\n\n", diagnosis, confidence);
    let mut all_stderr = String::new();
    let mut success = true;

    for cmd in &commands {
        info!(command = %cmd, "Running LLM-suggested command");

        match tokio::process::Command::new("bash")
            .args(["-c", cmd])
            .output()
            .await
        {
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
                    warn!(command = %cmd, "LLM fix command failed");
                    success = false;
                    break;
                }
            }
            Err(e) => {
                warn!(command = %cmd, error = %e, "Failed to execute LLM command");
                all_stderr.push_str(&format!("exec error: {}\n", e));
                success = false;
                break;
            }
        }
    }

    let duration_ms = start.elapsed().as_millis() as i64;

    Some(FixOutcome {
        anomaly: anomaly.to_string(),
        fix_source: "ollama".to_string(),
        commands_run: commands,
        stdout: all_stdout,
        stderr: all_stderr,
        success,
        duration_ms,
    })
}

async fn gather_evidence(check: &CheckResult) -> String {
    let mut evidence = String::new();

    // Get service status if relevant
    if let Some(unit) = check.context.get("service") {
        if let Ok(output) = tokio::process::Command::new("systemctl")
            .args(["status", unit, "--no-pager", "-l"])
            .output()
            .await
        {
            evidence.push_str("=== systemctl status ===\n");
            evidence.push_str(&String::from_utf8_lossy(&output.stdout));
            evidence.push('\n');
        }

        // Get recent journal logs
        if let Ok(output) = tokio::process::Command::new("journalctl")
            .args(["-u", unit, "--no-pager", "-n", "30", "--since", "30 min ago"])
            .output()
            .await
        {
            evidence.push_str("=== recent logs ===\n");
            evidence.push_str(&String::from_utf8_lossy(&output.stdout));
            evidence.push('\n');
        }
    }

    // Get system resource summary
    if let Ok(output) = tokio::process::Command::new("free")
        .args(["-h"])
        .output()
        .await
    {
        evidence.push_str("=== memory ===\n");
        evidence.push_str(&String::from_utf8_lossy(&output.stdout));
        evidence.push('\n');
    }

    if let Ok(output) = tokio::process::Command::new("df")
        .args(["-h", "/"])
        .output()
        .await
    {
        evidence.push_str("=== disk ===\n");
        evidence.push_str(&String::from_utf8_lossy(&output.stdout));
        evidence.push('\n');
    }

    // Truncate if too long
    if evidence.len() > 4000 {
        evidence.truncate(4000);
        evidence.push_str("\n... (truncated)");
    }

    evidence
}
