use std::collections::HashMap;
use tracing::warn;

use super::{CheckResult, CheckStatus, Severity};
use crate::config::{DataCheckConfig, DataCheckKind};

pub async fn check_data(dc: &DataCheckConfig, pool: &sqlx::PgPool) -> CheckResult {
    match dc.kind {
        DataCheckKind::SqlCount => check_sql_count(dc, pool).await,
        DataCheckKind::SqlCountMax => check_sql_count_max(dc, pool).await,
        DataCheckKind::HttpJsonCount => check_http_json_count(dc).await,
    }
}

async fn check_sql_count(dc: &DataCheckConfig, pool: &sqlx::PgPool) -> CheckResult {
    let query = match &dc.query {
        Some(q) => q,
        None => {
            return CheckResult {
                name: dc.name.clone(),
                check_type: "data_sql_count".to_string(),
                status: CheckStatus::Critical,
                severity: Severity::Critical,
                message: format!("{}: no query defined", dc.name),
                raw_value: None,
                context: HashMap::new(),
            };
        }
    };

    match sqlx::query_scalar::<_, i64>(query).fetch_one(pool).await {
        Ok(count) => {
            let min = dc.min_count.unwrap_or(0);
            if count >= min {
                CheckResult {
                    name: dc.name.clone(),
                    check_type: "data_sql_count".to_string(),
                    status: CheckStatus::Ok,
                    severity: Severity::Info,
                    message: format!("{}: count={} (min={})", dc.name, count, min),
                    raw_value: Some(count.to_string()),
                    context: HashMap::new(),
                }
            } else {
                CheckResult {
                    name: dc.name.clone(),
                    check_type: "data_sql_count".to_string(),
                    status: CheckStatus::Warning,
                    severity: Severity::Warning,
                    message: format!("{}: count={} below min={}", dc.name, count, min),
                    raw_value: Some(count.to_string()),
                    context: HashMap::new(),
                }
            }
        }
        Err(e) => {
            warn!(check = %dc.name, error = %e, "SQL count check failed");
            CheckResult {
                name: dc.name.clone(),
                check_type: "data_sql_count".to_string(),
                status: CheckStatus::Critical,
                severity: Severity::Critical,
                message: format!("{}: query failed: {}", dc.name, e),
                raw_value: None,
                context: HashMap::new(),
            }
        }
    }
}

async fn check_sql_count_max(dc: &DataCheckConfig, pool: &sqlx::PgPool) -> CheckResult {
    let query = match &dc.query {
        Some(q) => q,
        None => {
            return CheckResult {
                name: dc.name.clone(),
                check_type: "data_sql_count_max".to_string(),
                status: CheckStatus::Critical,
                severity: Severity::Critical,
                message: format!("{}: no query defined", dc.name),
                raw_value: None,
                context: HashMap::new(),
            };
        }
    };

    match sqlx::query_scalar::<_, i64>(query).fetch_one(pool).await {
        Ok(count) => {
            let max = dc.max_count.unwrap_or(i64::MAX);
            if count <= max {
                CheckResult {
                    name: dc.name.clone(),
                    check_type: "data_sql_count_max".to_string(),
                    status: CheckStatus::Ok,
                    severity: Severity::Info,
                    message: format!("{}: count={} (max={})", dc.name, count, max),
                    raw_value: Some(count.to_string()),
                    context: HashMap::new(),
                }
            } else {
                CheckResult {
                    name: dc.name.clone(),
                    check_type: "data_sql_count_max".to_string(),
                    status: CheckStatus::Warning,
                    severity: Severity::Warning,
                    message: format!("{}: count={} exceeds max={}", dc.name, count, max),
                    raw_value: Some(count.to_string()),
                    context: HashMap::new(),
                }
            }
        }
        Err(e) => {
            warn!(check = %dc.name, error = %e, "SQL count max check failed");
            CheckResult {
                name: dc.name.clone(),
                check_type: "data_sql_count_max".to_string(),
                status: CheckStatus::Critical,
                severity: Severity::Critical,
                message: format!("{}: query failed: {}", dc.name, e),
                raw_value: None,
                context: HashMap::new(),
            }
        }
    }
}

async fn check_http_json_count(dc: &DataCheckConfig) -> CheckResult {
    let url = match &dc.url {
        Some(u) => u,
        None => {
            return CheckResult {
                name: dc.name.clone(),
                check_type: "data_http_json_count".to_string(),
                status: CheckStatus::Critical,
                severity: Severity::Critical,
                message: format!("{}: no URL defined", dc.name),
                raw_value: None,
                context: HashMap::new(),
            };
        }
    };

    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return CheckResult {
                name: dc.name.clone(),
                check_type: "data_http_json_count".to_string(),
                status: CheckStatus::Critical,
                severity: Severity::Critical,
                message: format!("{}: HTTP client error: {}", dc.name, e),
                raw_value: None,
                context: HashMap::new(),
            };
        }
    };

    match client.get(url).send().await {
        Ok(resp) => match resp.json::<serde_json::Value>().await {
            Ok(json) => {
                let json_path = dc.json_path.as_deref().unwrap_or("data");
                let count = match json.get(json_path) {
                    Some(serde_json::Value::Array(arr)) => arr.len() as i64,
                    Some(serde_json::Value::Number(n)) => n.as_i64().unwrap_or(0),
                    _ => 0,
                };

                let min = dc.min_count.unwrap_or(0);
                if count >= min {
                    CheckResult {
                        name: dc.name.clone(),
                        check_type: "data_http_json_count".to_string(),
                        status: CheckStatus::Ok,
                        severity: Severity::Info,
                        message: format!("{}: count={} (min={})", dc.name, count, min),
                        raw_value: Some(count.to_string()),
                        context: HashMap::new(),
                    }
                } else {
                    CheckResult {
                        name: dc.name.clone(),
                        check_type: "data_http_json_count".to_string(),
                        status: CheckStatus::Warning,
                        severity: Severity::Warning,
                        message: format!("{}: count={} below min={}", dc.name, count, min),
                        raw_value: Some(count.to_string()),
                        context: HashMap::new(),
                    }
                }
            }
            Err(e) => CheckResult {
                name: dc.name.clone(),
                check_type: "data_http_json_count".to_string(),
                status: CheckStatus::Critical,
                severity: Severity::Critical,
                message: format!("{}: failed to parse JSON: {}", dc.name, e),
                raw_value: None,
                context: HashMap::new(),
            },
        },
        Err(e) => CheckResult {
            name: dc.name.clone(),
            check_type: "data_http_json_count".to_string(),
            status: CheckStatus::Critical,
            severity: Severity::Critical,
            message: format!("{}: HTTP request failed: {}", dc.name, e),
            raw_value: None,
            context: HashMap::new(),
        },
    }
}
