use sonarr_core::env::Env;
use sonarr_core::{Config, ConfigOverrides, SecretString, SonarrClient};
use std::path::Path;

/// Builds a [`SonarrClient`] from config read through `env`, with the CLI
/// flags as the top layer, and returns it with the configured log level.
pub(crate) fn load(
    env: &impl Env,
    config_path: Option<&Path>,
    base_url: Option<&str>,
    api_key: Option<&str>,
) -> sonarr_core::Result<(SonarrClient, Option<String>)> {
    let config = Config::load_with_env(
        ConfigOverrides {
            config_path: config_path.map(Path::to_path_buf),
            base_url: base_url.map(str::to_string),
            api_key: api_key.map(SecretString::from),
        },
        env,
    )?;
    Ok((SonarrClient::from_config(&config)?, config.log_level))
}
