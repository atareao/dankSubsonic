use anyhow::{Context, Result};
use dirs::config_dir;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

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

/// Resuelve la ruta del fichero de configuración del daemon.
///
/// Prioridad (de mayor a menor): `explicit` (CLI `--config`), `env_override`
/// (`DANK_SUBSONIC_CONFIG`) y, por defecto, `<xdg_config_dir>/dank-subsonic/settings.json`.
pub fn resolve_config_path(
    explicit: Option<&Path>,
    env_override: Option<&Path>,
    xdg_config_dir: &Path,
) -> PathBuf {
    if let Some(p) = explicit {
        return p.to_path_buf();
    }
    if let Some(p) = env_override {
        return p.to_path_buf();
    }
    xdg_config_dir.join("dank-subsonic/settings.json")
}

/// Ruta legacy (dentro del plugin de DMS), solo para migración de lectura.
pub fn legacy_config_path(xdg_config_dir: &Path) -> PathBuf {
    xdg_config_dir.join("dms/plugins/dankSubsonic/settings.json")
}

/// Extrae el valor de `--config <path>` o `--config=<path>` de los argumentos.
///
/// No usa dependencias externas (no `clap`). Devuelve el primer valor presente.
pub fn parse_config_arg<I: IntoIterator<Item = String>>(args: I) -> Option<PathBuf> {
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        if arg == "--config" {
            return iter.next().map(PathBuf::from);
        }
        if let Some(value) = arg.strip_prefix("--config=") {
            return Some(PathBuf::from(value));
        }
    }
    None
}

/// Carga la configuración resolviendo la ruta y aplicando la migración legacy.
///
/// Si la ruta resuelta existe, se carga. Si no, pero la legacy sí existe, se
/// carga la legacy (con warning). La ruta legacy NUNCA se escribe.
pub fn load_from_dirs(
    explicit: Option<&Path>,
    env_override: Option<&Path>,
    xdg_config_dir: &Path,
) -> Result<Config> {
    let path = resolve_config_path(explicit, env_override, xdg_config_dir);
    if path.exists() {
        return Config::load_from_path(&path);
    }

    let legacy = legacy_config_path(xdg_config_dir);
    if legacy.exists() {
        tracing::warn!(
            "Using legacy config at {:?}; move it to {:?} to silence this warning",
            legacy,
            path
        );
        return Config::load_from_path(&legacy);
    }

    tracing::warn!("Config file not found at {:?}, using defaults", path);
    Ok(Config::default())
}

impl Config {
    /// Carga la configuración desde la ruta resuelta (sin override explícito).
    // API pública conservada para uso externo; internamente se usa `load_with`.
    #[allow(dead_code)]
    pub fn load() -> Result<Self> {
        Self::load_with(None)
    }

    /// Carga la configuración admitiendo un `--config <path>` explícito.
    pub fn load_with(explicit: Option<PathBuf>) -> Result<Self> {
        let xdg = config_dir().context("Could not determine config directory")?;
        let env_override = std::env::var_os("DANK_SUBSONIC_CONFIG").map(PathBuf::from);
        load_from_dirs(explicit.as_deref(), env_override.as_deref(), &xdg)
    }

    /// Lee y deserializa un fichero de configuración concreto.
    pub fn load_from_path(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {:?}", path))?;

        let config: Config = serde_json::from_str(&content)
            .with_context(|| format!("Failed to parse config file: {:?}", path))?;

        tracing::info!("Loaded config from {:?}", path);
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

    /// Ruta de escritura por defecto (la NUEVA, nunca la legacy).
    fn config_path() -> Result<PathBuf> {
        let xdg = config_dir().context("Could not determine config directory")?;
        let env_override = std::env::var_os("DANK_SUBSONIC_CONFIG").map(PathBuf::from);
        Ok(resolve_config_path(None, env_override.as_deref(), &xdg))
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
    use std::path::Path;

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

    // ------- decouple-daemon-config (RED) -------

    #[test]
    fn test_resolve_config_path_default() {
        let p = resolve_config_path(None, None, Path::new("/home/u/.config"));
        assert_eq!(p, Path::new("/home/u/.config/dank-subsonic/settings.json"));
    }

    #[test]
    fn test_resolve_config_path_env_override() {
        let p = resolve_config_path(
            None,
            Some(Path::new("/tmp/x.json")),
            Path::new("/home/u/.config"),
        );
        assert_eq!(p, Path::new("/tmp/x.json"));
    }

    #[test]
    fn test_resolve_config_path_cli_wins_over_env() {
        let p = resolve_config_path(
            Some(Path::new("/etc/c.json")),
            Some(Path::new("/tmp/x.json")),
            Path::new("/home/u/.config"),
        );
        assert_eq!(p, Path::new("/etc/c.json"));
    }

    #[test]
    fn test_legacy_config_path() {
        let p = legacy_config_path(Path::new("/home/u/.config"));
        assert_eq!(
            p,
            Path::new("/home/u/.config/dms/plugins/dankSubsonic/settings.json")
        );
    }

    #[test]
    fn test_load_from_dirs_migrates_from_legacy() {
        let tmp = tempfile::tempdir().unwrap();
        let xdg = tmp.path();
        let legacy = xdg.join("dms/plugins/dankSubsonic/settings.json");
        std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        std::fs::write(
            &legacy,
            r#"{"server_url":"https://legacy.example","username":"u","password":"p"}"#,
        )
        .unwrap();

        let cfg = load_from_dirs(None, None, xdg).unwrap();
        assert_eq!(cfg.server_url, "https://legacy.example");

        // La ruta legacy NUNCA se escribe y no se crea la nueva.
        let new_path = xdg.join("dank-subsonic/settings.json");
        assert!(!new_path.exists());
    }

    #[test]
    fn test_load_from_dirs_prefers_new_over_legacy() {
        let tmp = tempfile::tempdir().unwrap();
        let xdg = tmp.path();
        let legacy = xdg.join("dms/plugins/dankSubsonic/settings.json");
        std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        std::fs::write(
            &legacy,
            r#"{"server_url":"https://legacy.example","username":"u","password":"p"}"#,
        )
        .unwrap();
        let new = xdg.join("dank-subsonic/settings.json");
        std::fs::create_dir_all(new.parent().unwrap()).unwrap();
        std::fs::write(
            &new,
            r#"{"server_url":"https://new.example","username":"u","password":"p"}"#,
        )
        .unwrap();

        let cfg = load_from_dirs(None, None, xdg).unwrap();
        assert_eq!(cfg.server_url, "https://new.example");
    }

    #[test]
    fn test_load_from_dirs_default_when_none() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = load_from_dirs(None, None, tmp.path()).unwrap();
        assert_eq!(cfg.port, 47821);
        assert_eq!(cfg.server_url, "");
    }

    #[test]
    fn test_load_from_dirs_explicit_path_used() {
        let tmp = tempfile::tempdir().unwrap();
        let xdg = tmp.path();
        let custom = xdg.join("custom.json");
        std::fs::write(
            &custom,
            r#"{"server_url":"https://custom.example","username":"u","password":"p"}"#,
        )
        .unwrap();
        let cfg = load_from_dirs(Some(custom.as_path()), None, xdg).unwrap();
        assert_eq!(cfg.server_url, "https://custom.example");
    }

    #[test]
    fn test_parse_config_arg_space_form() {
        let args = vec![
            "bin".to_string(),
            "--config".to_string(),
            "/tmp/c.json".to_string(),
        ];
        assert_eq!(parse_config_arg(args), Some(PathBuf::from("/tmp/c.json")));
    }

    #[test]
    fn test_parse_config_arg_equals_form() {
        let args = vec!["bin".to_string(), "--config=/etc/d.json".to_string()];
        assert_eq!(parse_config_arg(args), Some(PathBuf::from("/etc/d.json")));
    }

    #[test]
    fn test_parse_config_arg_absent() {
        let args = vec!["bin".to_string(), "--verbose".to_string()];
        assert_eq!(parse_config_arg(args), None);
    }
}
