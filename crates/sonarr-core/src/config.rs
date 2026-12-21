//! Loads Sonarr client configuration from overrides, environment variables
//! and files.
//!
//! [`Config::load`] resolves each key from the highest layer that supplies it:
//! [`ConfigOverrides`] (typically command-line flags), environment variables,
//! environment file variables, `config.toml`, then defaults. Only the winning
//! API key source is opened, so a broken lower layer cannot fail a load that
//! never needed it. Variables ending in `_FILE` follow the Docker secrets
//! convention and have surrounding whitespace removed when read.
//!
//! # Example
//!
//! ```
//! use std::time::Duration;
//! use sonarr_core::{Config, ConfigOverrides, ExposeSecret, SecretString};
//! use sonarr_core::env::MapEnv;
//!
//! # fn main() -> Result<(), sonarr_core::Error> {
//! let env = MapEnv::new()
//!     .with("SONARR_BASE_URL", "https://sonarr.example.test")
//!     .with("SONARR_HTTP_TIMEOUT_SECS", "45")
//!     .with("SONARR_API_KEY_FILE", "/__sonarr_core_docs__/missing-api-key");
//! let overrides = ConfigOverrides {
//!     config_path: Some("/__sonarr_core_docs__/missing.toml".into()),
//!     api_key: Some(SecretString::from("cli-key")),
//!     ..ConfigOverrides::default()
//! };
//! let config = Config::load_with_env(overrides, &env)?;
//!
//! assert_eq!(config.base_url.as_str(), "https://sonarr.example.test/");
//! assert_eq!(config.timeout, Duration::from_secs(45));
//! assert_eq!(config.api_key.expose_secret(), "cli-key");
//! # Ok(())
//! # }
//! ```

use crate::Result;
use crate::client::{DEFAULT_TIMEOUT, DEFAULT_TRANSFER_TIMEOUT};
use crate::env::{Env, SystemEnv, env_non_empty, env_non_empty_u64};
use crate::error::{ConfigError, Error};
use crate::transport::BaseUrl;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Default Sonarr base URL (override via `--base-url` / `SONARR_BASE_URL`).
const DEFAULT_BASE_URL: &str = "http://localhost:8989";

/// Top-level configuration for the API client.
///
/// `Debug` omits extension tables and redacts the API key.
#[derive(Clone)]
pub struct Config {
    /// Upstream API base URL.
    pub base_url: BaseUrl,
    /// API key sent as the `X-Api-Key` header.
    pub api_key: SecretString,
    /// Log level filter, such as `info` or `debug`, when one is configured.
    /// Each binary validates it and chooses its own default.
    pub log_level: Option<String>,
    /// Limit for a JSON request. Connecting is always limited to 10 seconds.
    pub timeout: Duration,
    /// Limit for a download or upload.
    pub transfer_timeout: Duration,
    mcp: Option<toml::Table>,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("base_url", &self.base_url)
            .field("api_key", &self.api_key)
            .field("log_level", &self.log_level)
            .field("timeout", &self.timeout)
            .field("transfer_timeout", &self.transfer_timeout)
            .finish_non_exhaustive()
    }
}

impl Config {
    /// Builds a configuration for `base_url` and `api_key` with the default
    /// timeouts and no log level.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::time::Duration;
    /// use sonarr_core::{Config, SecretString};
    ///
    /// let config = Config::new("http://localhost:8989".parse()?, SecretString::from("key"));
    /// assert_eq!(config.timeout, Duration::from_secs(30));
    /// # Ok::<(), sonarr_core::error::ConfigError>(())
    /// ```
    pub fn new(base_url: BaseUrl, api_key: SecretString) -> Self {
        Self {
            base_url,
            api_key,
            log_level: None,
            timeout: DEFAULT_TIMEOUT,
            transfer_timeout: DEFAULT_TRANSFER_TIMEOUT,
            mcp: None,
        }
    }
}

/// Values that sit above every other configuration layer, typically
/// command-line flags.
///
/// A `Some` value beats the matching `SONARR_*` variable, its `_FILE` variant
/// and `config.toml`; a winning `api_key` means no lower layer's secret file
/// is read.
#[derive(Debug, Clone, Default)]
pub struct ConfigOverrides {
    /// Config file to read instead of `SONARR_CONFIG` or the default location.
    pub config_path: Option<PathBuf>,
    /// Upstream API base URL.
    pub base_url: Option<String>,
    /// API key sent as the `X-Api-Key` header.
    pub api_key: Option<SecretString>,
}

/// Optional core settings and the opaque `[mcp]` table.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    base_url: Option<String>,
    api_key: Option<String>,
    api_key_file: Option<String>,
    #[serde(default)]
    log: LogFile,
    #[serde(default)]
    http: HttpFile,
    mcp: Option<toml::Table>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct LogFile {
    level: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct HttpFile {
    timeout_secs: Option<u64>,
    transfer_timeout_secs: Option<u64>,
}

impl Config {
    /// Loads configuration from `overrides`, the process environment and the
    /// config file. The `[mcp]` table is kept for the binary to decode via
    /// [`extension`](Self::extension).
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`] with one of these [`ConfigError`] variants:
    ///
    /// - [`ReadFile`](ConfigError::ReadFile) when the selected config file,
    ///   or the API key file that wins, cannot be read.
    /// - [`Toml`](ConfigError::Toml) when the config file is not valid TOML.
    /// - [`UnknownKey`](ConfigError::UnknownKey) when it contains an unknown
    ///   key at the top level or in `[log]` or `[http]`.
    /// - [`ConflictingKeys`](ConfigError::ConflictingKeys) when the config
    ///   file supplies the key and sets both `api_key` and `api_key_file`.
    /// - [`BlankApiKey`](ConfigError::BlankApiKey) when the winning API key
    ///   source is empty or whitespace-only.
    /// - [`InvalidBaseUrl`](ConfigError::InvalidBaseUrl) when the base URL is
    ///   not usable.
    /// - [`InvalidEnv`](ConfigError::InvalidEnv) or
    ///   [`InvalidValue`](ConfigError::InvalidValue) when a timeout, from the
    ///   environment or the config file, is not a positive whole number of
    ///   seconds.
    ///
    /// Returns [`Error::MissingApiKey`] when no layer supplies an API key.
    pub fn load(overrides: ConfigOverrides) -> Result<Self> {
        Self::load_with_env(overrides, &SystemEnv)
    }

    /// [`load`](Self::load) with an injectable [`Env`] for testing.
    ///
    /// # Examples
    ///
    /// ```
    /// use sonarr_core::env::MapEnv;
    /// use sonarr_core::error::ConfigError;
    /// use sonarr_core::{Config, ConfigOverrides, Error};
    ///
    /// let env = MapEnv::new().with("SONARR_API_KEY", "   ");
    /// let overrides = ConfigOverrides {
    ///     config_path: Some("/__sonarr_core_docs__/missing.toml".into()),
    ///     ..ConfigOverrides::default()
    /// };
    /// let error = Config::load_with_env(overrides, &env).unwrap_err();
    /// assert!(matches!(error, Error::Config(ConfigError::BlankApiKey { .. })));
    /// ```
    ///
    /// # Errors
    ///
    /// The same as [`load`](Self::load).
    pub fn load_with_env(overrides: ConfigOverrides, env: &impl Env) -> Result<Self> {
        let resolved = Self::resolve_config_path(overrides.config_path.as_deref(), env);
        let file = match resolved {
            Some(ref path) if path.exists() => read_config_file(path)?,
            _ => ConfigFile::default(),
        };

        let base_url = overrides
            .base_url
            .or_else(|| env_non_empty(env, "SONARR_BASE_URL"))
            .or(file.base_url)
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());
        let base_url = BaseUrl::try_from(base_url.as_str())?;
        let log_level = env_non_empty(env, "SONARR_LOG_LEVEL").or(file.log.level);
        let timeout = resolve_timeout(
            env,
            "SONARR_HTTP_TIMEOUT_SECS",
            "http.timeout_secs",
            file.http.timeout_secs,
        )?
        .unwrap_or(DEFAULT_TIMEOUT);
        let transfer_timeout = resolve_timeout(
            env,
            "SONARR_HTTP_TRANSFER_TIMEOUT_SECS",
            "http.transfer_timeout_secs",
            file.http.transfer_timeout_secs,
        )?
        .unwrap_or(DEFAULT_TRANSFER_TIMEOUT);
        let api_key =
            Self::resolve_api_key(overrides.api_key, file.api_key, file.api_key_file, env)?
                .ok_or(Error::MissingApiKey)?;

        Ok(Self {
            base_url,
            api_key,
            log_level,
            timeout,
            transfer_timeout,
            mcp: file.mcp,
        })
    }

    /// Returns the raw `[mcp]` table when present. Other names return `None`.
    pub fn extension(&self, name: &str) -> Option<&toml::Table> {
        match name {
            "mcp" => self.mcp.as_ref(),
            _ => None,
        }
    }

    /// Resolves the API key from the highest layer that supplies one:
    /// `override_value`, `SONARR_API_KEY`, `SONARR_API_KEY_FILE`, then
    /// `api_key` or `api_key_file` from TOML. Lower layers are never read.
    fn resolve_api_key(
        override_value: Option<SecretString>,
        file_value: Option<String>,
        file_path: Option<String>,
        env: &impl Env,
    ) -> Result<Option<SecretString>> {
        // `SONARR_API_KEY` is read raw: a set-but-empty value is a blank winner,
        // not an unset layer.
        let key = if let Some(key) = override_value {
            non_blank(key, "--api-key")?
        } else if let Some(v) = env.get("SONARR_API_KEY") {
            non_blank(SecretString::from(v), "SONARR_API_KEY")?
        } else if let Some(p) = env_non_empty(env, "SONARR_API_KEY_FILE") {
            read_secret_file(&p, "SONARR_API_KEY_FILE")?
        } else {
            match (file_value, file_path) {
                (Some(_), Some(_)) => {
                    return Err(ConfigError::ConflictingKeys {
                        first: "api_key",
                        second: "api_key_file",
                    }
                    .into());
                }
                (Some(v), None) => non_blank(SecretString::from(v), "api_key")?,
                (None, Some(p)) => read_secret_file(&p, "api_key_file")?,
                (None, None) => return Ok(None),
            }
        };
        Ok(Some(key))
    }

    /// Determines the config file path from the explicit argument,
    /// `SONARR_CONFIG`, then [`default_config_path`] for the platform config
    /// and home directories.
    pub fn resolve_config_path(path: Option<&Path>, env: &impl Env) -> Option<PathBuf> {
        if let Some(p) = path {
            return Some(p.to_path_buf());
        }
        if let Some(p) = env_non_empty(env, "SONARR_CONFIG") {
            return Some(PathBuf::from(p));
        }
        default_config_path(dirs::config_dir(), dirs::home_dir())
    }
}

/// Chooses the default config file from the platform config and home
/// directories.
///
/// Returns `<config_dir>/sonarr/config.toml` when that file exists, and
/// otherwise `<home_dir>/.config/sonarr/config.toml` whether or not it exists.
///
/// # Examples
///
/// ```
/// use std::path::PathBuf;
/// use sonarr_core::config::default_config_path;
///
/// assert_eq!(
///     default_config_path(None, Some(PathBuf::from("/home/me"))),
///     Some(PathBuf::from("/home/me/.config/sonarr/config.toml")),
/// );
/// assert_eq!(default_config_path(None, None), None);
/// ```
pub fn default_config_path(
    config_dir: Option<PathBuf>,
    home_dir: Option<PathBuf>,
) -> Option<PathBuf> {
    match config_dir.map(|dir| dir.join("sonarr").join("config.toml")) {
        Some(path) if path.exists() => Some(path),
        _ => home_dir.map(|dir| dir.join(".config").join("sonarr").join("config.toml")),
    }
}

fn read_config_file(path: &Path) -> Result<ConfigFile> {
    let text = std::fs::read_to_string(path).map_err(|source| ConfigError::ReadFile {
        name: "config file",
        path: path.to_path_buf(),
        source,
    })?;
    toml::from_str(&text).map_err(|error| {
        let path = path.to_path_buf();
        let line = error
            .span()
            .and_then(|span| text.get(..span.start))
            .map(|before| before.matches('\n').count().saturating_add(1));
        // Other parser messages can quote configured values, including credentials.
        if let Some(line) = line
            && error.message().starts_with("unknown field ")
        {
            ConfigError::UnknownKey {
                path,
                line,
                message: error.message().to_owned(),
            }
        } else {
            ConfigError::Toml { path, line }
        }
        .into()
    })
}

/// The timeout from `var`, else from the config file's `key`, when either is
/// set.
fn resolve_timeout(
    env: &impl Env,
    var: &'static str,
    key: &'static str,
    file_value: Option<u64>,
) -> Result<Option<Duration>> {
    const REASON: &str = "expected a positive whole number of seconds";
    if let Some(secs) = env_non_empty_u64(env, var)? {
        if secs == 0 {
            return Err(ConfigError::InvalidEnv {
                var,
                reason: REASON,
            }
            .into());
        }
        return Ok(Some(Duration::from_secs(secs)));
    }
    match file_value {
        Some(0) => Err(ConfigError::InvalidValue {
            key,
            reason: REASON,
        }
        .into()),
        other => Ok(other.map(Duration::from_secs)),
    }
}

/// Reads the secret in the file at `path`, named by `source`, trimming
/// surrounding whitespace.
fn read_secret_file(path: &str, source: &'static str) -> Result<SecretString> {
    let raw = std::fs::read_to_string(path).map_err(|error| ConfigError::ReadFile {
        name: source,
        path: PathBuf::from(path),
        source: error,
    })?;
    non_blank(
        SecretString::from(raw.trim().to_string()),
        &format!("{source} ({path})"),
    )
}

/// Rejects a winning API key that is empty or whitespace-only, naming `source`.
fn non_blank(key: SecretString, source: &str) -> Result<SecretString> {
    if key.expose_secret().trim().is_empty() {
        return Err(ConfigError::BlankApiKey {
            source_name: source.to_owned(),
        }
        .into());
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::MapEnv;

    /// Overrides that select `path` as the config file and nothing else.
    fn at(path: &Path) -> ConfigOverrides {
        ConfigOverrides {
            config_path: Some(path.to_path_buf()),
            ..ConfigOverrides::default()
        }
    }

    /// An environment that supplies an API key and nothing else.
    fn keyed() -> MapEnv {
        MapEnv::new().with("SONARR_API_KEY", "env-key")
    }

    /// The API key `load_with_env` resolves, panicking on any error.
    fn loaded_key(overrides: ConfigOverrides, env: &MapEnv) -> String {
        Config::load_with_env(overrides, env)
            .unwrap()
            .api_key
            .expose_secret()
            .to_string()
    }

    /// The `Error::Config` `load_with_env` fails with.
    fn config_error_value(overrides: ConfigOverrides, env: &MapEnv) -> ConfigError {
        match Config::load_with_env(overrides, env) {
            Err(Error::Config(error)) => error,
            other => panic!("expected Error::Config, got {other:?}"),
        }
    }

    /// The `Error::Config` message `load_with_env` fails with.
    fn config_error(overrides: ConfigOverrides, env: &MapEnv) -> String {
        config_error_value(overrides, env).to_string()
    }

    const MISSING: &str = "/__sonarr_core_tests__/missing.toml";
    const MISSING_KEY_FILE: &str = "/__sonarr_core_tests__/missing-api-key";

    #[test]
    fn defaults_apply_when_only_a_key_is_set() {
        let config = Config::load_with_env(at(Path::new(MISSING)), &keyed()).unwrap();
        assert_eq!(config.base_url.as_str(), "http://localhost:8989/");
        assert_eq!(config.log_level, None);
        assert_eq!(config.timeout, Duration::from_secs(30));
        assert_eq!(config.transfer_timeout, Duration::from_secs(300));
    }

    #[test]
    fn no_api_key_from_any_layer_is_missing_api_key() {
        let error = Config::load_with_env(at(Path::new(MISSING)), &MapEnv::new()).unwrap_err();
        assert!(matches!(error, Error::MissingApiKey), "{error:?}");
    }

    #[test]
    fn debug_never_shows_the_api_key() {
        let file = config_file(
            r#"[mcp]
api_key = "MCP_SECRET_SENTINEL""#,
        );
        let overrides = ConfigOverrides {
            api_key: Some(SecretString::from("hunter2-api-key")),
            ..at(file.path())
        };
        let config = Config::load_with_env(overrides.clone(), &MapEnv::new()).unwrap();
        let debug = format!("{config:?}");
        assert!(debug.contains("transfer_timeout"), "{debug}");
        assert!(!debug.contains("hunter2"));
        assert_eq!(
            config.extension("mcp").unwrap()["api_key"].as_str(),
            Some("MCP_SECRET_SENTINEL")
        );
        assert!(!debug.contains("MCP_SECRET_SENTINEL"));
        assert!(!format!("{overrides:?}").contains("hunter2"));
    }

    #[test]
    fn toml_keys_load_and_env_beats_them() {
        let file = config_file(
            "base_url = \"http://toml.example.test:8989\"\napi_key = \"toml-key\"\n\
             [log]\nlevel = \"debug\"\n[http]\ntimeout_secs = 12\ntransfer_timeout_secs = 600\n\
             [mcp]\nread_only = true\n",
        );
        let config = Config::load_with_env(at(file.path()), &MapEnv::new()).unwrap();
        assert_eq!(config.base_url.as_str(), "http://toml.example.test:8989/");
        assert_eq!(config.api_key.expose_secret(), "toml-key");
        assert_eq!(config.log_level.as_deref(), Some("debug"));
        assert_eq!(config.timeout, Duration::from_secs(12));
        assert_eq!(config.transfer_timeout, Duration::from_secs(600));

        let env = MapEnv::new()
            .with("SONARR_LOG_LEVEL", "trace")
            .with("SONARR_HTTP_TIMEOUT_SECS", "5")
            .with("SONARR_HTTP_TRANSFER_TIMEOUT_SECS", "50");
        let overridden = Config::load_with_env(at(file.path()), &env).unwrap();
        assert_eq!(overridden.log_level.as_deref(), Some("trace"));
        assert_eq!(overridden.timeout, Duration::from_secs(5));
        assert_eq!(overridden.transfer_timeout, Duration::from_secs(50));
    }

    #[test]
    fn invalid_timeout_env_names_the_variable_not_the_value() {
        for var in [
            "SONARR_HTTP_TIMEOUT_SECS",
            "SONARR_HTTP_TRANSFER_TIMEOUT_SECS",
        ] {
            for raw in ["abc", "0"] {
                let error = config_error_value(at(Path::new(MISSING)), &keyed().with(var, raw));
                let ConfigError::InvalidEnv { var: named, .. } = error else {
                    panic!("expected InvalidEnv, got {error:?}");
                };
                assert_eq!(named, var);
                let text = format!("{error} {error:?}");
                assert!(text.contains(var), "{text}");
                if raw == "abc" {
                    assert!(!text.contains(raw), "{text}");
                }
            }
        }
    }

    #[test]
    fn zero_toml_timeout_is_an_invalid_value_naming_the_key() {
        let file = config_file("[http]\ntransfer_timeout_secs = 0\n");
        let error = config_error_value(at(file.path()), &keyed());
        assert!(
            matches!(
                error,
                ConfigError::InvalidValue {
                    key: "http.transfer_timeout_secs",
                    ..
                }
            ),
            "{error:?}"
        );
    }

    fn assert_unknown_key(source: &str, line: usize, message: &str) {
        let file = config_file(source);
        let error = Config::load(at(file.path())).unwrap_err();
        let Error::Config(ConfigError::UnknownKey {
            path,
            line: actual,
            message: detail,
        }) = &error
        else {
            panic!("expected an unknown key, got {error:?}");
        };
        assert_eq!(path, file.path());
        assert_eq!(*actual, line);
        assert_eq!(detail, message);
        assert_eq!(
            error.to_string(),
            format!(
                "invalid TOML in {} at line {line}: {message}",
                path.display()
            )
        );
    }

    #[test]
    fn unknown_top_level_key() {
        assert_unknown_key(
            "foo = 1",
            1,
            "unknown field `foo`, expected one of `base_url`, `api_key`, `api_key_file`, `log`, `http`, `mcp`",
        );
    }

    #[test]
    fn unknown_log_key() {
        assert_unknown_key(
            "[log]\ncolour = \"x\"",
            2,
            "unknown field `colour`, expected `level`",
        );
    }

    #[test]
    fn unknown_http_keys() {
        for source in [
            "\n[http]\nconnect_timeout_secs = 10",
            "\n[http]\ntimout_secs = 120",
        ] {
            let (key, _) = source.lines().last().unwrap().split_once(" = ").unwrap();
            assert_unknown_key(
                source,
                3,
                &format!(
                    "unknown field `{key}`, expected `timeout_secs` or `transfer_timeout_secs`"
                ),
            );
        }
    }

    #[test]
    fn unknown_key_never_quotes_values() {
        let file =
            config_file("api_key = \"API_KEY_SENTINEL\"\nfoo = \"UNKNOWN_VALUE_SENTINEL\"\n");
        let error = config_error_value(at(file.path()), &MapEnv::new());
        let text = format!("{error} {error:?}");
        assert!(text.contains("`foo`"), "{text}");
        assert!(!text.contains("API_KEY_SENTINEL"), "{text}");
        assert!(!text.contains("UNKNOWN_VALUE_SENTINEL"), "{text}");
    }

    #[test]
    fn toml_syntax_error_never_quotes_the_file() {
        let file = config_file("api_key = \"SECRET\"\nbase_url = \n");
        let error = config_error_value(at(file.path()), &MapEnv::new());
        let text = format!("{error} {error:?}");
        assert!(!text.contains("SECRET"), "{text}");
        assert!(
            matches!(error, ConfigError::Toml { line: Some(2), .. }),
            "{error:?}"
        );
    }

    #[test]
    fn toml_type_error_never_quotes_the_file() {
        let file =
            config_file("api_key = \"SECRET\"\n[http]\ntimeout_secs = \"TYPE_VALUE_SENTINEL\"\n");
        let error = config_error_value(at(file.path()), &MapEnv::new());
        let text = format!("{error} {error:?}");
        assert!(!text.contains("SECRET"), "{text}");
        assert!(!text.contains("TYPE_VALUE_SENTINEL"), "{text}");
        assert_eq!(
            error.to_string(),
            format!("invalid TOML in {} at line 3", file.path().display())
        );
        assert!(matches!(error, ConfigError::Toml { .. }), "{error:?}");
    }

    #[test]
    fn invalid_base_url_is_a_config_error() {
        let env = keyed().with("SONARR_BASE_URL", "ftp://sonarr.example.test");
        let error = config_error_value(at(Path::new(MISSING)), &env);
        assert!(
            matches!(error, ConfigError::InvalidBaseUrl { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn extension_returns_only_the_named_table() {
        let file = config_file("api_key = \"toml-key\"\n[mcp]\nread_only = true\n");
        let config = Config::load_with_env(at(file.path()), &MapEnv::new()).unwrap();
        assert_eq!(config.api_key.expose_secret(), "toml-key");
        assert_eq!(
            config.extension("mcp").unwrap()["read_only"].as_bool(),
            Some(true)
        );
        assert!(config.extension("other").is_none());

        let absent = Config::load_with_env(at(Path::new(MISSING)), &keyed()).unwrap();
        assert!(absent.extension("mcp").is_none());
    }

    #[test]
    fn default_config_path_prefers_an_existing_file_in_the_config_dir() {
        let config_dir = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let expected = config_dir.path().join("sonarr").join("config.toml");
        std::fs::create_dir_all(expected.parent().unwrap()).unwrap();
        std::fs::write(&expected, "").unwrap();
        assert_eq!(
            default_config_path(
                Some(config_dir.path().to_path_buf()),
                Some(home.path().to_path_buf())
            ),
            Some(expected)
        );
    }

    #[test]
    fn default_config_path_falls_back_to_home_when_the_config_dir_has_no_file() {
        let config_dir = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        assert_eq!(
            default_config_path(
                Some(config_dir.path().to_path_buf()),
                Some(home.path().to_path_buf())
            ),
            Some(
                home.path()
                    .join(".config")
                    .join("sonarr")
                    .join("config.toml")
            )
        );
    }

    #[test]
    fn default_config_path_uses_home_without_a_config_dir() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(
            default_config_path(None, Some(home.path().to_path_buf())),
            Some(
                home.path()
                    .join(".config")
                    .join("sonarr")
                    .join("config.toml")
            )
        );
    }

    #[test]
    fn default_config_path_is_none_without_either_directory() {
        let config_dir = tempfile::tempdir().unwrap();
        assert_eq!(default_config_path(None, None), None);
        assert_eq!(
            default_config_path(Some(config_dir.path().to_path_buf()), None),
            None
        );
    }

    #[test]
    fn env_api_key_beats_file_value() {
        let file = config_file("api_key = \"from-toml\"\n");
        let env = MapEnv::new().with("SONARR_API_KEY", "from-env");
        assert_eq!(loaded_key(at(file.path()), &env), "from-env");
    }

    #[test]
    fn cli_api_key_wins_without_opening_the_env_key_file() {
        let overrides = ConfigOverrides {
            api_key: Some(SecretString::from("cli-key")),
            ..at(Path::new(MISSING))
        };
        let env = MapEnv::new().with("SONARR_API_KEY_FILE", MISSING_KEY_FILE);
        assert_eq!(loaded_key(overrides, &env), "cli-key");
    }

    #[test]
    fn cli_base_url_beats_env() {
        let overrides = ConfigOverrides {
            base_url: Some("https://cli.example.test".into()),
            ..at(Path::new(MISSING))
        };
        let env = keyed().with("SONARR_BASE_URL", "https://env.example.test");
        let config = Config::load_with_env(overrides, &env).unwrap();
        assert_eq!(config.base_url.as_str(), "https://cli.example.test/");
    }

    #[test]
    fn env_api_key_hides_a_toml_key_conflict() {
        let file = config_file(&format!(
            "api_key = \"from-toml\"\napi_key_file = \"{MISSING_KEY_FILE}\"\n"
        ));
        let env = MapEnv::new().with("SONARR_API_KEY", "from-env");
        assert_eq!(loaded_key(at(file.path()), &env), "from-env");
    }

    #[test]
    fn toml_value_and_file_conflict_errors() {
        let file = config_file(&format!(
            "api_key = \"from-toml\"\napi_key_file = \"{MISSING_KEY_FILE}\"\n"
        ));
        assert_eq!(
            config_error(at(file.path()), &MapEnv::new()),
            "set either api_key or api_key_file, not both"
        );
    }

    #[test]
    fn blank_cli_api_key_is_an_error_naming_the_flag() {
        let overrides = ConfigOverrides {
            api_key: Some(SecretString::from("  ")),
            ..at(Path::new(MISSING))
        };
        let env = MapEnv::new().with("SONARR_API_KEY", "from-env");
        assert_eq!(config_error(overrides, &env), "--api-key is blank");
    }

    #[test]
    fn empty_env_api_key_is_an_error_naming_the_variable() {
        let file = config_file("api_key = \"from-toml\"\n");
        let env = MapEnv::new().with("SONARR_API_KEY", "");
        assert_eq!(
            config_error(at(file.path()), &env),
            "SONARR_API_KEY is blank"
        );
    }

    #[test]
    fn blank_key_files_and_toml_keys_name_their_source() {
        let blank = config_file(" \n");
        let blank_path = blank.path().to_str().unwrap();
        let env = MapEnv::new().with("SONARR_API_KEY_FILE", blank_path);
        assert_eq!(
            config_error(at(Path::new(MISSING)), &env),
            format!("SONARR_API_KEY_FILE ({blank_path}) is blank")
        );
        let file = config_file("api_key = \" \"\n");
        assert_eq!(
            config_error(at(file.path()), &MapEnv::new()),
            "api_key is blank"
        );
        let key_file_config = config_file(&format!("api_key_file = \"{blank_path}\"\n"));
        assert_eq!(
            config_error(at(key_file_config.path()), &MapEnv::new()),
            format!("api_key_file ({blank_path}) is blank")
        );
    }

    #[test]
    fn missing_env_key_file_error_names_the_variable_and_path() {
        let env = MapEnv::new().with("SONARR_API_KEY_FILE", MISSING_KEY_FILE);
        let message = config_error(at(Path::new(MISSING)), &env);
        assert!(message.contains("SONARR_API_KEY_FILE"), "{message}");
        assert!(message.contains(MISSING_KEY_FILE), "{message}");
    }

    #[test]
    fn missing_toml_key_file_error_names_the_key_and_path() {
        let file = config_file(&format!("api_key_file = \"{MISSING_KEY_FILE}\"\n"));
        let message = config_error(at(file.path()), &MapEnv::new());
        assert!(message.contains("api_key_file"), "{message}");
        assert!(message.contains(MISSING_KEY_FILE), "{message}");
    }

    #[test]
    fn base_url_env_overrides_default() {
        let env = keyed().with("SONARR_BASE_URL", "https://api.example.test");
        let config = Config::load_with_env(at(Path::new(MISSING)), &env).unwrap();
        assert_eq!(config.base_url.as_str(), "https://api.example.test/");
    }

    #[test]
    fn api_key_file_is_read_and_trimmed() {
        use std::io::Write;

        let mut file = tempfile::NamedTempFile::new().unwrap();
        write!(file, "  secret-key\n\n").unwrap();
        let path = file.path().to_str().unwrap().to_string();

        let env = MapEnv::new().with("SONARR_API_KEY_FILE", path);
        assert_eq!(loaded_key(at(Path::new(MISSING)), &env), "secret-key");
    }

    /// Writes `toml` to a temporary config file kept alive by the returned handle.
    fn config_file(toml: &str) -> tempfile::NamedTempFile {
        use std::io::Write;

        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(toml.as_bytes()).unwrap();
        file
    }
}
