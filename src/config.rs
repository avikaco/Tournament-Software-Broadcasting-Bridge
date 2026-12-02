use std::path::{Path, PathBuf};

use clap::Parser;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// CLI arguments for overriding config path at runtime.
#[derive(Debug, Parser)]
#[command(name = "vmix-tournament-software-bridge", version, about)]
pub struct CliArgs {
    /// Path to TOML configuration file (defaults to ./config.toml if present)
    #[arg(short, long, env = "VMIX_BRIDGE_CONFIG")]
    pub config: Option<PathBuf>,
}

/// Top-level application configuration loaded from TOML and environment variables.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct AppConfig {
    pub scoreboard: ScoreboardConfig,
    pub http: HttpConfig,
}

/// Scoreboard TCP polling configuration.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct ScoreboardConfig {
    pub host: String,
    pub port: u16,
    pub poll_interval_ms: u64,
    pub backoff_step_ms: u64,
    pub max_poll_interval_ms: u64,
    pub request_timeout_ms: u64,
    pub client_name: String,
    pub client_port: u16,
    pub skip_register: bool,
}

impl Default for ScoreboardConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_owned(),
            port: 13334,
            poll_interval_ms: 800,
            backoff_step_ms: 200,
            max_poll_interval_ms: 5000,
            request_timeout_ms: 2000,
            client_name: "Tournament TV".to_owned(),
            client_port: 13333,
            skip_register: false,
        }
    }
}

/// HTTP & WebSocket server configuration.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct HttpConfig {
    pub host: String,
    pub port: u16,
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_owned(),
            port: 9000,
        }
    }
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("configuration file not found at {0}")]
    MissingExplicitFile(PathBuf),
    #[error("failed to load configuration: {0}")]
    Load(#[from] config::ConfigError),
}

impl AppConfig {
    /// Loads configuration from `.env`, an optional TOML file, and `VMIX_BRIDGE_*` env vars.
    ///
    /// If `explicit_path` is `Some`, the file must exist; otherwise `./config.toml` (and
    /// `<exe_dir>/config.toml`) are checked optionally before falling back to defaults.
    pub fn load(explicit_path: Option<&Path>) -> Result<Self, ConfigError> {
        let _ = dotenvy::dotenv();

        let mut builder = config::Config::builder();

        if let Some(path) = explicit_path {
            if !path.exists() {
                return Err(ConfigError::MissingExplicitFile(path.to_path_buf()));
            }
            builder = builder.add_source(config::File::from(path));
        } else if let Some(discovered) = discover_default_config_path() {
            builder = builder.add_source(config::File::from(discovered));
        }

        builder = builder.add_source(
            config::Environment::with_prefix("VMIX_BRIDGE")
                .prefix_separator("_")
                .separator("__")
                .try_parsing(true),
        );

        let settings = builder.build()?;
        let parsed: Self = settings.try_deserialize()?;
        Ok(parsed)
    }
}

fn discover_default_config_path() -> Option<PathBuf> {
    let cwd_candidate = PathBuf::from("config.toml");
    if cwd_candidate.exists() {
        return Some(cwd_candidate);
    }

    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("config.toml")))
        .filter(|path| path.exists())
}
