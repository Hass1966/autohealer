use serde::Deserialize;
use std::path::Path;

use crate::error::AppError;

#[derive(Debug, Deserialize, Clone)]
pub struct Config {
    pub general: GeneralConfig,
    pub database: DatabaseConfig,
    pub ollama: OllamaConfig,
    #[serde(default)]
    pub services: Vec<ServiceConfig>,
    #[serde(default)]
    pub data_checks: Vec<DataCheckConfig>,
    #[serde(default)]
    pub resources: ResourceConfig,
    #[serde(default)]
    pub known_fixes: Vec<KnownFixConfig>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct GeneralConfig {
    pub check_interval_secs: u64,
    pub api_port: u16,
    pub alerts_dir: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct DatabaseConfig {
    pub url_env: String,
    #[serde(default = "default_max_connections")]
    pub max_connections: u32,
}

fn default_max_connections() -> u32 {
    5
}

#[derive(Debug, Deserialize, Clone)]
pub struct OllamaConfig {
    pub url: String,
    pub model: String,
    #[serde(default)]
    pub enabled: bool,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ServiceConfig {
    pub name: String,
    pub systemd_unit: String,
    pub health_url: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct DataCheckConfig {
    pub name: String,
    pub kind: DataCheckKind,
    pub query: Option<String>,
    pub url: Option<String>,
    pub json_path: Option<String>,
    pub min_count: Option<i64>,
    pub max_count: Option<i64>,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum DataCheckKind {
    SqlCount,
    SqlCountMax,
    HttpJsonCount,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ResourceConfig {
    #[serde(default = "default_disk_warn")]
    pub disk_warn_pct: u64,
    #[serde(default = "default_ram_warn")]
    pub ram_warn_pct: u64,
    #[serde(default = "default_cpu_warn")]
    pub ollama_cpu_warn_pct: u64,
    #[serde(default = "default_cpu_window")]
    pub ollama_cpu_window_secs: u64,
}

impl Default for ResourceConfig {
    fn default() -> Self {
        Self {
            disk_warn_pct: 85,
            ram_warn_pct: 90,
            ollama_cpu_warn_pct: 300,
            ollama_cpu_window_secs: 900,
        }
    }
}

fn default_disk_warn() -> u64 {
    85
}
fn default_ram_warn() -> u64 {
    90
}
fn default_cpu_warn() -> u64 {
    300
}
fn default_cpu_window() -> u64 {
    900
}

#[derive(Debug, Deserialize, Clone)]
pub struct KnownFixConfig {
    pub anomaly: String,
    pub commands: Vec<String>,
    #[serde(default = "default_cooldown")]
    pub cooldown_secs: i64,
    pub verify_command: Option<String>,
}

fn default_cooldown() -> i64 {
    300
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, AppError> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| AppError::Config(format!("Failed to read config file: {e}")))?;
        let config: Config = toml::from_str(&content)
            .map_err(|e| AppError::Config(format!("Failed to parse config: {e}")))?;
        Ok(config)
    }
}
