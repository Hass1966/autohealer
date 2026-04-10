pub mod data;
pub mod resource;
pub mod service;

use serde::Serialize;
use sqlx::PgPool;

use crate::config::Config;

#[derive(Debug, Clone, Serialize)]
pub struct CheckResult {
    pub name: String,
    pub check_type: String,
    pub status: CheckStatus,
    pub severity: Severity,
    pub message: String,
    pub raw_value: Option<String>,
    /// Contextual info used by fix layer (e.g. service unit name)
    #[serde(skip)]
    pub context: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Ok,
    Warning,
    Critical,
}

impl std::fmt::Display for CheckStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CheckStatus::Ok => write!(f, "ok"),
            CheckStatus::Warning => write!(f, "warning"),
            CheckStatus::Critical => write!(f, "critical"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warning,
    Critical,
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Severity::Info => write!(f, "info"),
            Severity::Warning => write!(f, "warning"),
            Severity::Critical => write!(f, "critical"),
        }
    }
}

impl CheckResult {
    pub fn is_failing(&self) -> bool {
        !matches!(self.status, CheckStatus::Ok)
    }

    /// Returns the anomaly key used to match known fixes.
    pub fn anomaly_key(&self) -> Option<String> {
        if !self.is_failing() {
            return None;
        }
        let key = match self.check_type.as_str() {
            "service_active" => "service_not_active".to_string(),
            "service_health" => "service_health_failed".to_string(),
            "resource_disk" => "disk_space_warning".to_string(),
            "resource_ram" => "high_ram".to_string(),
            "resource_cpu" => "ollama_high_cpu".to_string(),
            "data_sql_count" | "data_sql_count_max" => return None,
            "data_http_json_count" => {
                if self.name.contains("ollama") {
                    "ollama_no_models".to_string()
                } else {
                    return None;
                }
            }
            _ => return None,
        };
        Some(key)
    }
}

pub async fn run_all_checks(config: &Config, pool: &PgPool) -> Vec<CheckResult> {
    let mut results = Vec::new();

    // Service checks
    for svc in &config.services {
        results.extend(service::check_service(svc).await);
    }

    // Data checks
    for dc in &config.data_checks {
        results.push(data::check_data(dc, pool).await);
    }

    // Resource checks
    results.extend(resource::check_resources(&config.resources).await);

    results
}
