//! Server configuration: core client config + MCP-specific settings.
//!
//! [`ServerConfig`] embeds the core [`Config`] and adds an [`McpConfig`] for
//! the MCP server's tool behaviour. Both are loaded from the same
//! `config.toml`: core fields at the top level, MCP fields under `[mcp]`.
//! Environment overrides use the `SONARR_MCP_*` prefix; a set but malformed
//! value is a [`ConfigError::InvalidEnv`] that names the variable but not its
//! value.

use serde::Deserialize;
use sonarr_core::env::{Env, SystemEnv, env_non_empty, env_non_empty_u64};
use sonarr_core::error::ConfigError;
use sonarr_core::{Config, ConfigOverrides};

const ENV_MCP_MAX_RESPONSE_BYTES: &str = "SONARR_MCP_MAX_RESPONSE_BYTES";
const ENV_MCP_CONFIRM_DESTRUCTIVE: &str = "SONARR_MCP_CONFIRM_DESTRUCTIVE";
const ENV_MCP_READ_ONLY: &str = "SONARR_MCP_READ_ONLY";

/// Default cap on the serialized size of a tool result: 64 KiB. A larger
/// result crowds an agent's context, so the agent is told to narrow the call
/// instead.
const DEFAULT_MAX_RESPONSE_BYTES: usize = 65_536;

/// When destructive tools ask the client for confirmation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum ConfirmDestructive {
    /// Confirm when the client can elicit, otherwise run.
    #[default]
    Auto,
    /// Confirm when the client can elicit, otherwise refuse.
    Require,
    /// Never confirm.
    Off,
}

impl ConfirmDestructive {
    /// Parses the environment spelling of a policy.
    fn from_env(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "require" => Some(Self::Require),
            "off" => Some(Self::Off),
            _ => None,
        }
    }
}

/// MCP-server-specific settings.
///
/// # Examples
///
/// ```
/// use sonarr_mcp::{ConfirmDestructive, McpConfig};
///
/// let mut settings = McpConfig::default();
/// assert_eq!(settings.max_response_bytes, 65_536);
/// assert_eq!(settings.confirm_destructive, ConfirmDestructive::Auto);
///
/// settings.read_only = true;
/// ```
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
#[non_exhaustive]
pub struct McpConfig {
    /// Maximum serialized size (bytes) of a whole tool result. A larger
    /// result is replaced with a bounded `response_too_large` tool error or,
    /// when a write succeeded, with a short receipt. Defaults to 64 KiB.
    pub max_response_bytes: usize,
    /// When destructive tools ask the client for confirmation.
    pub confirm_destructive: ConfirmDestructive,
    /// Expose and allow only tools explicitly annotated as read-only.
    pub read_only: bool,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
            confirm_destructive: ConfirmDestructive::default(),
            read_only: false,
        }
    }
}

/// Full server configuration.
#[derive(Debug, Clone)]
pub(crate) struct ServerConfig {
    /// Upstream API client config.
    pub core: Config,
    /// MCP server settings.
    pub mcp: McpConfig,
}

impl ServerConfig {
    /// Loads core config + `[mcp]` from the overridden path (or default), then
    /// env overrides; `overrides` are the top layer for the core keys.
    ///
    /// Reads environment variables from the real process environment via
    /// [`SystemEnv`]. For test injection, see [`ServerConfig::load_with_env`].
    ///
    /// # Errors
    ///
    /// Returns errors from [`Config::load`], [`ConfigError::InvalidExtension`]
    /// when `[mcp]` contains unknown keys or invalid values, and
    /// [`ConfigError::InvalidEnv`] when a `SONARR_MCP_*` variable is malformed.
    pub(crate) fn load(overrides: ConfigOverrides) -> sonarr_core::Result<Self> {
        Self::load_with_env(overrides, &SystemEnv)
    }

    /// Like [`ServerConfig::load`], but reads env vars from the given [`Env`].
    ///
    /// # Errors
    ///
    /// Returns the errors of [`ServerConfig::load`].
    pub(crate) fn load_with_env(
        overrides: ConfigOverrides,
        env: &impl Env,
    ) -> sonarr_core::Result<Self> {
        let core = Config::load_with_env(overrides, env)?;
        let mut mcp = core
            .extension("mcp")
            .map(decode_mcp)
            .transpose()?
            .unwrap_or_default();
        apply_mcp_env(&mut mcp, env)?;
        Ok(Self { core, mcp })
    }
}

fn decode_mcp(table: &toml::Table) -> Result<McpConfig, ConfigError> {
    table.clone().try_into().map_err(|error: toml::de::Error| {
        let message = error.message();
        ConfigError::InvalidExtension {
            table: "mcp",
            message: message
                .starts_with("unknown field ")
                .then(|| message.to_owned()),
        }
    })
}

fn apply_mcp_env(mcp: &mut McpConfig, env: &impl Env) -> Result<(), ConfigError> {
    if let Some(val) = env_non_empty_u64(env, ENV_MCP_MAX_RESPONSE_BYTES)? {
        // Saturate rather than truncate on 32-bit targets: an absurdly large cap
        // becomes effectively unbounded.
        mcp.max_response_bytes = usize::try_from(val).unwrap_or(usize::MAX);
    }
    if let Some(raw) = env_non_empty(env, ENV_MCP_CONFIRM_DESTRUCTIVE) {
        mcp.confirm_destructive =
            ConfirmDestructive::from_env(&raw).ok_or(ConfigError::InvalidEnv {
                var: ENV_MCP_CONFIRM_DESTRUCTIVE,
                reason: "expected auto, require or off",
            })?;
    }
    if let Some(raw) = env_non_empty(env, ENV_MCP_READ_ONLY) {
        mcp.read_only = raw
            .parse::<bool>()
            .map_err(|_invalid| ConfigError::InvalidEnv {
                var: ENV_MCP_READ_ONLY,
                reason: "expected true or false",
            })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonarr_core::env::MapEnv;
    use std::path::Path;

    /// Overrides that select `path` as the config file and supply an API key.
    fn at(path: &Path) -> ConfigOverrides {
        ConfigOverrides {
            config_path: Some(path.to_path_buf()),
            api_key: Some(sonarr_core::SecretString::from("test-key")),
            ..ConfigOverrides::default()
        }
    }

    /// Overrides that select no config file and supply an API key.
    fn keyed() -> ConfigOverrides {
        at(Path::new("/nonexistent/sonarr-mcp-test-config.toml"))
    }

    fn load(env: &MapEnv) -> sonarr_core::Result<ServerConfig> {
        ServerConfig::load_with_env(keyed(), env)
    }

    #[test]
    fn api_key_flag_wins_without_reading_the_key_file_variable() {
        let overrides = ConfigOverrides {
            api_key: Some(sonarr_core::SecretString::from("cli-key")),
            ..keyed()
        };
        let env = MapEnv::new().with(
            "SONARR_API_KEY_FILE",
            "/nonexistent/sonarr-mcp-test-api-key",
        );
        let config = ServerConfig::load_with_env(overrides, &env).unwrap();
        assert_eq!(
            sonarr_core::ExposeSecret::expose_secret(&config.core.api_key),
            "cli-key"
        );
    }

    fn config_file(source: &str) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), source).unwrap();
        file
    }

    fn load_file(source: &str) -> sonarr_core::Result<ServerConfig> {
        ServerConfig::load_with_env(at(config_file(source).path()), &MapEnv::new())
    }

    #[test]
    fn unknown_mcp_key_names_table_and_key() {
        let source = "[mcp]\nraed_only = true";
        let (key, _) = source.lines().last().unwrap().split_once(" = ").unwrap();
        let error = load_file(source).unwrap_err();
        assert!(matches!(
            error,
            sonarr_core::Error::Config(ConfigError::InvalidExtension { .. })
        ));
        let message = error.to_string();
        assert!(message.contains("[mcp]"), "{message}");
        assert!(
            message.contains(&format!("unknown field `{key}`")),
            "{message}"
        );
    }

    #[test]
    fn invalid_mcp_value_names_table_only() {
        let error = load_file("[mcp]\nmax_response_bytes = \"big\"").unwrap_err();
        assert!(matches!(
            error,
            sonarr_core::Error::Config(ConfigError::InvalidExtension { message: None, .. })
        ));
        assert_eq!(error.to_string(), "invalid [mcp] table");
    }

    #[test]
    fn mcp_config_from_toml() {
        let toml_str = r#"
[mcp]
max_response_bytes = 2048
confirm_destructive = "require"
"#;
        let parsed = load_file(toml_str).unwrap();
        assert_eq!(parsed.mcp.max_response_bytes, 2048);
        assert_eq!(parsed.mcp.confirm_destructive, ConfirmDestructive::Require);
        for (spelling, policy) in [
            ("auto", ConfirmDestructive::Auto),
            ("require", ConfirmDestructive::Require),
            ("off", ConfirmDestructive::Off),
        ] {
            let spelled =
                load_file(&format!("[mcp]\nconfirm_destructive = \"{spelling}\"\n")).unwrap();
            assert_eq!(spelled.mcp.confirm_destructive, policy);
        }
        load_file("[mcp]\nconfirm_destructive = true\n").unwrap_err();
    }

    #[test]
    fn max_response_bytes_defaults_to_64_kib() {
        assert_eq!(McpConfig::default().max_response_bytes, 65_536);
    }

    #[test]
    fn confirm_destructive_defaults_to_auto() {
        assert_eq!(
            McpConfig::default().confirm_destructive,
            ConfirmDestructive::Auto
        );
    }

    #[test]
    fn confirm_destructive_env_selects_the_policy() {
        for (raw, policy) in [
            ("off", ConfirmDestructive::Off),
            (" Require ", ConfirmDestructive::Require),
            ("AUTO", ConfirmDestructive::Auto),
        ] {
            let env = MapEnv::new().with(ENV_MCP_CONFIRM_DESTRUCTIVE, raw);
            assert_eq!(load(&env).unwrap().mcp.confirm_destructive, policy);
        }
    }

    #[test]
    fn max_response_bytes_env_override_applies() {
        let env = MapEnv::new().with(ENV_MCP_MAX_RESPONSE_BYTES, "4096");
        let config = load(&env).unwrap();
        assert_eq!(config.mcp.max_response_bytes, 4096);
    }

    #[test]
    fn read_only_precedence_default_file_env_flag() {
        use crate::shared::{Args, apply_cli_overrides};
        use clap::Parser;

        assert!(!McpConfig::default().read_only);
        assert!(!load_file("[mcp]").unwrap().mcp.read_only);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[mcp]\nread_only = true\n").unwrap();
        let mut config = ServerConfig::load_with_env(at(&path), &MapEnv::new()).unwrap();
        assert!(config.mcp.read_only, "file beats default");
        apply_cli_overrides(&mut config, &Args::parse_from(["sonarr-mcp"]));
        assert!(config.mcp.read_only, "absent flag preserves configuration");
        let env = MapEnv::new().with(ENV_MCP_READ_ONLY, "false");
        let mut env_config = ServerConfig::load_with_env(at(&path), &env).unwrap();
        assert!(!env_config.mcp.read_only, "env beats file");
        apply_cli_overrides(
            &mut env_config,
            &Args::parse_from(["sonarr-mcp", "--read-only"]),
        );
        assert!(env_config.mcp.read_only, "flag beats false env");
        std::fs::write(&path, "[mcp]\nread_only = false\n").unwrap();
        let true_env = MapEnv::new().with(ENV_MCP_READ_ONLY, "true");
        assert!(
            ServerConfig::load_with_env(at(&path), &true_env)
                .unwrap()
                .mcp
                .read_only
        );
    }

    #[test]
    fn a_malformed_variable_is_named_without_its_value() {
        for (var, raw, reason) in [
            (ENV_MCP_READ_ONLY, "SENTINEL", "expected true or false"),
            (ENV_MCP_READ_ONLY, "1", "expected true or false"),
            (
                ENV_MCP_CONFIRM_DESTRUCTIVE,
                "SENTINEL",
                "expected auto, require or off",
            ),
            (
                ENV_MCP_CONFIRM_DESTRUCTIVE,
                "true",
                "expected auto, require or off",
            ),
            (
                ENV_MCP_MAX_RESPONSE_BYTES,
                "SENTINEL",
                "expected a whole number",
            ),
        ] {
            let error = load(&MapEnv::new().with(var, raw)).unwrap_err();
            assert!(
                matches!(
                    &error,
                    sonarr_core::Error::Config(ConfigError::InvalidEnv { var: named, .. })
                        if *named == var
                ),
                "{error:?}"
            );
            let text = error.public_message().into_owned();
            assert_eq!(text, format!("invalid {var}: {reason}"));
            assert!(!format!("{error:?}").contains("SENTINEL"), "{error:?}");
        }
    }

    #[test]
    fn an_empty_variable_leaves_the_setting_alone() {
        let env = MapEnv::new()
            .with(ENV_MCP_READ_ONLY, "")
            .with(ENV_MCP_CONFIRM_DESTRUCTIVE, "");
        let config = load(&env).unwrap();
        assert!(!config.mcp.read_only);
        assert_eq!(config.mcp.confirm_destructive, ConfirmDestructive::Auto);
    }
}
