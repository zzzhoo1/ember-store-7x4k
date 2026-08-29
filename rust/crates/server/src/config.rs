use anyhow::Result;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub server:  ServerConfig,
    pub storage: StorageConfig,
    pub auth:    AuthConfig,
    #[serde(default)]
    pub compression: CompressionConfig,
    #[serde(default)]
    pub logging: LoggingConfig,
    #[serde(default)]
    pub encryption: EncryptionConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    #[serde(default = "default_address")]
    pub address: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub tls: TlsConfig,
    #[serde(default = "default_shutdown_timeout")]
    pub shutdown_timeout_secs: u64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct TlsConfig {
    pub enabled:   bool,
    pub cert_file: String,
    pub key_file:  String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StorageConfig {
    #[serde(default = "default_data_dir")]
    pub data_dir: String,
    #[serde(default = "default_metadata_dir")]
    pub metadata_dir: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuthConfig {
    pub admin_access_key: String,
    pub admin_secret_key: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CompressionConfig {
    pub enabled: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct LoggingConfig {
    pub enabled:   bool,
    pub file_path: String,
    #[serde(default = "default_log_level")]
    pub level: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct EncryptionConfig {
    pub enabled: bool,
    pub key:     String,
}

fn default_address()          -> String { "0.0.0.0".into() }
fn default_port()             -> u16    { 9000 }
fn default_shutdown_timeout() -> u64    { 30 }
fn default_data_dir()         -> String { "./data".into() }
fn default_metadata_dir()     -> String { "./metadata".into() }
fn default_log_level()        -> String { "info".into() }

impl Config {
    pub fn load(path: &str) -> Result<Self> {
        let content = std::fs::read_to_string(path)
            .unwrap_or_else(|_| include_str!("../../../configs/vaults3.yaml").to_string());
        let cfg: Self = serde_yaml::from_str(&content)
            .map_err(|e| anyhow::anyhow!("Config parse error: {e}"))?;
        Ok(cfg)
    }
}
