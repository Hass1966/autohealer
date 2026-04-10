use std::collections::HashMap;
use tokio::process::Command;
use tracing::warn;

use super::{CheckResult, CheckStatus, Severity};
use crate::config::ResourceConfig;

pub async fn check_resources(config: &ResourceConfig) -> Vec<CheckResult> {
    let mut results = Vec::new();
    results.push(check_disk(config).await);
    results.push(check_ram(config).await);
    results.push(check_ollama_cpu(config).await);
    results
}

async fn check_disk(config: &ResourceConfig) -> CheckResult {
    let output = Command::new("df")
        .args(["--output=pcent", "/"])
        .output()
        .await;

    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let pct = stdout
                .lines()
                .nth(1)
                .and_then(|line| line.trim().trim_end_matches('%').parse::<u64>().ok())
                .unwrap_or(0);

            if pct >= config.disk_warn_pct {
                CheckResult {
                    name: "disk_usage".to_string(),
                    check_type: "resource_disk".to_string(),
                    status: CheckStatus::Warning,
                    severity: Severity::Warning,
                    message: format!("Disk usage at {}% (threshold: {}%)", pct, config.disk_warn_pct),
                    raw_value: Some(pct.to_string()),
                    context: HashMap::new(),
                }
            } else {
                CheckResult {
                    name: "disk_usage".to_string(),
                    check_type: "resource_disk".to_string(),
                    status: CheckStatus::Ok,
                    severity: Severity::Info,
                    message: format!("Disk usage at {}%", pct),
                    raw_value: Some(pct.to_string()),
                    context: HashMap::new(),
                }
            }
        }
        Err(e) => {
            warn!(error = %e, "Failed to check disk usage");
            CheckResult {
                name: "disk_usage".to_string(),
                check_type: "resource_disk".to_string(),
                status: CheckStatus::Critical,
                severity: Severity::Critical,
                message: format!("Failed to check disk: {}", e),
                raw_value: None,
                context: HashMap::new(),
            }
        }
    }
}

async fn check_ram(config: &ResourceConfig) -> CheckResult {
    match tokio::fs::read_to_string("/proc/meminfo").await {
        Ok(content) => {
            let mut total = 0u64;
            let mut available = 0u64;

            for line in content.lines() {
                if line.starts_with("MemTotal:") {
                    total = parse_meminfo_kb(line);
                } else if line.starts_with("MemAvailable:") {
                    available = parse_meminfo_kb(line);
                }
            }

            if total == 0 {
                return CheckResult {
                    name: "ram_usage".to_string(),
                    check_type: "resource_ram".to_string(),
                    status: CheckStatus::Critical,
                    severity: Severity::Critical,
                    message: "Could not parse /proc/meminfo".to_string(),
                    raw_value: None,
                    context: HashMap::new(),
                };
            }

            let used_pct = ((total - available) * 100) / total;

            if used_pct >= config.ram_warn_pct {
                CheckResult {
                    name: "ram_usage".to_string(),
                    check_type: "resource_ram".to_string(),
                    status: CheckStatus::Warning,
                    severity: Severity::Warning,
                    message: format!("RAM usage at {}% (threshold: {}%)", used_pct, config.ram_warn_pct),
                    raw_value: Some(used_pct.to_string()),
                    context: HashMap::new(),
                }
            } else {
                CheckResult {
                    name: "ram_usage".to_string(),
                    check_type: "resource_ram".to_string(),
                    status: CheckStatus::Ok,
                    severity: Severity::Info,
                    message: format!("RAM usage at {}%", used_pct),
                    raw_value: Some(used_pct.to_string()),
                    context: HashMap::new(),
                }
            }
        }
        Err(e) => {
            warn!(error = %e, "Failed to read /proc/meminfo");
            CheckResult {
                name: "ram_usage".to_string(),
                check_type: "resource_ram".to_string(),
                status: CheckStatus::Critical,
                severity: Severity::Critical,
                message: format!("Failed to check RAM: {}", e),
                raw_value: None,
                context: HashMap::new(),
            }
        }
    }
}

fn parse_meminfo_kb(line: &str) -> u64 {
    line.split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0)
}

async fn check_ollama_cpu(config: &ResourceConfig) -> CheckResult {
    // Use ps to get CPU% of ollama process
    let output = Command::new("ps")
        .args(["-C", "ollama", "-o", "%cpu="])
        .output()
        .await;

    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let total_cpu: f64 = stdout
                .lines()
                .filter_map(|line| line.trim().parse::<f64>().ok())
                .sum();

            let cpu_pct = total_cpu as u64;

            if cpu_pct >= config.ollama_cpu_warn_pct {
                CheckResult {
                    name: "ollama_cpu".to_string(),
                    check_type: "resource_cpu".to_string(),
                    status: CheckStatus::Warning,
                    severity: Severity::Warning,
                    message: format!(
                        "Ollama CPU at {}% (threshold: {}%)",
                        cpu_pct, config.ollama_cpu_warn_pct
                    ),
                    raw_value: Some(cpu_pct.to_string()),
                    context: HashMap::new(),
                }
            } else {
                CheckResult {
                    name: "ollama_cpu".to_string(),
                    check_type: "resource_cpu".to_string(),
                    status: CheckStatus::Ok,
                    severity: Severity::Info,
                    message: format!("Ollama CPU at {}%", cpu_pct),
                    raw_value: Some(cpu_pct.to_string()),
                    context: HashMap::new(),
                }
            }
        }
        Err(e) => {
            warn!(error = %e, "Failed to check ollama CPU");
            CheckResult {
                name: "ollama_cpu".to_string(),
                check_type: "resource_cpu".to_string(),
                status: CheckStatus::Ok,
                severity: Severity::Info,
                message: "Ollama process not found (may not be running)".to_string(),
                raw_value: Some("0".to_string()),
                context: HashMap::new(),
            }
        }
    }
}
