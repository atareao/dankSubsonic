use anyhow::{Context, Result};
use dirs::config_dir;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Subsonic/Navidrome server URL (e.g., https://navidrome.example.com)
    pub server_url: String,
    /// Username for authentication
    pub username: String,
    /// Password (plain text or encrypted - encryption handled by QML)
    pub password: String,
    /// Whether to use API key instead of password
    #[serde(default)]
    pub use_api_key: bool,
    /// API key (if use_api_key is true)
    #[serde(default)]
    pub api_key: String,
    /// mpv Unix socket path
    #[serde(default = "default_mpv_socket")]
    pub mpv_socket: String,
    /// Cache directory for cover art
    #[serde(default = "default_cache_dir")]
    pub cache_dir: String,
    /// Preferred streaming quality: "low", "medium", "high", "lossless"
    #[serde(default = "default_quality")]
    pub preferred_quality: String,
    /// HTTP API port for QML communication
    #[serde(default = "default_port")]
    pub port: u16,
    /// Whether to enable debug logging
    #[serde(default)]
    pub debug: bool,
}

fn default_mpv_socket() -> String {
    "/tmp/mpv-dank-subsonic.sock".to_string()
}

fn default_cache_dir() -> String {
    if let Some(cache) = dirs::cache_dir() {
        cache
            .join("dms/dank-subsonic/covers")
            .to_string_lossy()
            .to_string()
    } else {
        "/tmp/dank-subsonic/covers".to_string()
    }
}

fn default_quality() -> String {
    "high".to_string()
}

fn default_port() -> u16 {
    47821
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server_url: String::new(),
            username: String::new(),
            password: String::new(),
            use_api_key: false,
            api_key: String::new(),
            mpv_socket: default_mpv_socket(),
            cache_dir: default_cache_dir(),
            preferred_quality: default_quality(),
            port: default_port(),
            debug: false,
        }
    }
}

impl Config {
    /// Load configuration from settings.json
    pub fn load() -> Result<Self> {
        let config_path = Self::config_path()?;

        if !config_path.exists() {
            tracing::warn!("Config file not found at {:?}, using defaults", config_path);
            return Ok(Self::default());
        }

        let content = std::fs::read_to_string(&config_path)
            .with_context(|| format!("Failed to read config file: {:?}", config_path))?;

        let config: Config = serde_json::from_str(&content)
            .with_context(|| format!("Failed to parse config file: {:?}", config_path))?;

        tracing::info!("Loaded config from {:?}", config_path);
        Ok(config)
    }

    /// Save configuration to settings.json
    // API conservada para uso externo.
    #[allow(dead_code)]
    pub fn save(&self) -> Result<()> {
        let config_path = Self::config_path()?;

        if let Some(parent) = config_path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create config directory: {:?}", parent))?;
        }

        let content = serde_json::to_string_pretty(self).context("Failed to serialize config")?;

        std::fs::write(&config_path, content)
            .with_context(|| format!("Failed to write config file: {:?}", config_path))?;

        tracing::info!("Saved config to {:?}", config_path);
        Ok(())
    }

    /// Get the path to the settings.json file
    fn config_path() -> Result<PathBuf> {
        let config_dir = config_dir().context("Could not determine config directory")?;
        Ok(config_dir.join("dms/plugins/dankSubsonic/settings.json"))
    }

    /// Expand tilde in paths
    pub fn expand_path(&self, path: &str) -> PathBuf {
        let trimmed = path.strip_prefix("~/").unwrap_or(path);
        if trimmed != path {
            if let Some(home) = dirs::home_dir() {
                return home.join(trimmed);
            }
        }
        PathBuf::from(path)
    }

    /// Get expanded cache directory
    pub fn cache_dir_path(&self) -> PathBuf {
        self.expand_path(&self.cache_dir)
    }

    /// Get expanded mpv socket path
    pub fn mpv_socket_path(&self) -> PathBuf {
        self.expand_path(&self.mpv_socket)
    }

    /// Validate the configuration
    pub fn validate(&self) -> Result<()> {
        if self.server_url.is_empty() {
            anyhow::bail!("server_url is required");
        }
        if self.username.is_empty() {
            anyhow::bail!("username is required");
        }
        if !self.use_api_key && self.password.is_empty() {
            anyhow::bail!("password is required when not using API key");
        }
        if self.use_api_key && self.api_key.is_empty() {
            anyhow::bail!("api_key is required when use_api_key is true");
        }
        if self.port == 0 {
            anyhow::bail!("port must be > 0");
        }
        Ok(())
    }

    /// Get the base URL for Subsonic API (ensures trailing slash)
    pub fn api_base_url(&self) -> String {
        let mut url = self.server_url.trim_end_matches('/').to_string();
        if !url.ends_with("/rest") {
            url.push_str("/rest");
        }
        url
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert_eq!(config.port, 47821);
        assert_eq!(config.preferred_quality, "high");
        assert!(config.mpv_socket.contains("mpv-dank-subsonic"));
    }

    #[test]
    fn test_api_base_url() {
        let config = Config {
            server_url: "https://example.com".to_string(),
            ..Config::default()
        };
        assert_eq!(config.api_base_url(), "https://example.com/rest");

        let config = Config {
            server_url: "https://example.com/".to_string(),
            ..Config::default()
        };
        assert_eq!(config.api_base_url(), "https://example.com/rest");

        let config = Config {
            server_url: "https://example.com/rest".to_string(),
            ..Config::default()
        };
        assert_eq!(config.api_base_url(), "https://example.com/rest");
    }

    #[test]
    fn test_validate() {
        let mut config = Config::default();
        assert!(config.validate().is_err());

        config.server_url = "https://example.com".to_string();
        config.username = "user".to_string();
        config.password = "pass".to_string();
        assert!(config.validate().is_ok());

        config.use_api_key = true;
        config.password = "".to_string();
        assert!(config.validate().is_err());

        config.api_key = "key".to_string();
        assert!(config.validate().is_ok());
    }
}
