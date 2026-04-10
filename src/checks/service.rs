use std::collections::HashMap;
use tokio::process::Command;
use tracing::warn;

use super::{CheckResult, CheckStatus, Severity};
use crate::config::ServiceConfig;

pub async fn check_service(svc: &ServiceConfig) -> Vec<CheckResult> {
    let mut results = Vec::new();

    // Check systemctl is-active
    let active_result = check_systemd_active(svc).await;
    let is_active = active_result.status == CheckStatus::Ok;
    results.push(active_result);

    // If service is active and has a health URL, check it
    if is_active {
        if let Some(url) = &svc.health_url {
            results.push(check_health_endpoint(svc, url).await);
        }
    }

    results
}

async fn check_systemd_active(svc: &ServiceConfig) -> CheckResult {
    let mut context = HashMap::new();
    context.insert("service".to_string(), svc.systemd_unit.clone());

    let output = Command::new("systemctl")
        .args(["is-active", &svc.systemd_unit])
        .output()
        .await;

    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if stdout == "active" {
                CheckResult {
                    name: svc.name.clone(),
                    check_type: "service_active".to_string(),
                    status: CheckStatus::Ok,
                    severity: Severity::Info,
                    message: format!("{} is active", svc.name),
                    raw_value: Some(stdout),
                    context,
                }
            } else {
                CheckResult {
                    name: svc.name.clone(),
                    check_type: "service_active".to_string(),
                    status: CheckStatus::Critical,
                    severity: Severity::Critical,
                    message: format!("{} is not active (status: {})", svc.name, stdout),
                    raw_value: Some(stdout),
                    context,
                }
            }
        }
        Err(e) => {
            warn!(service = %svc.name, error = %e, "Failed to run systemctl");
            CheckResult {
                name: svc.name.clone(),
                check_type: "service_active".to_string(),
                status: CheckStatus::Critical,
                severity: Severity::Critical,
                message: format!("Failed to check {}: {}", svc.name, e),
                raw_value: None,
                context,
            }
        }
    }
}

async fn check_health_endpoint(svc: &ServiceConfig, url: &str) -> CheckResult {
    let mut context = HashMap::new();
    context.insert("service".to_string(), svc.systemd_unit.clone());

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build();

    let client = match client {
        Ok(c) => c,
        Err(e) => {
            return CheckResult {
                name: svc.name.clone(),
                check_type: "service_health".to_string(),
                status: CheckStatus::Critical,
                severity: Severity::Critical,
                message: format!("Failed to create HTTP client: {}", e),
                raw_value: None,
                context,
            };
        }
    };

    match client.get(url).send().await {
        Ok(resp) => {
            let status_code = resp.status();
            if status_code.is_success() {
                CheckResult {
                    name: svc.name.clone(),
                    check_type: "service_health".to_string(),
                    status: CheckStatus::Ok,
                    severity: Severity::Info,
                    message: format!("{} health endpoint OK", svc.name),
                    raw_value: Some(status_code.to_string()),
                    context,
                }
            } else {
                CheckResult {
                    name: svc.name.clone(),
                    check_type: "service_health".to_string(),
                    status: CheckStatus::Warning,
                    severity: Severity::Warning,
                    message: format!("{} health endpoint returned {}", svc.name, status_code),
                    raw_value: Some(status_code.to_string()),
                    context,
                }
            }
        }
        Err(e) => CheckResult {
            name: svc.name.clone(),
            check_type: "service_health".to_string(),
            status: CheckStatus::Critical,
            severity: Severity::Critical,
            message: format!("{} health endpoint unreachable: {}", svc.name, e),
            raw_value: None,
            context,
        },
    }
}
