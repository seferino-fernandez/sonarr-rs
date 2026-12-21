use clap::{Parser, Subcommand};
use clap_verbosity_flag::Verbosity;

use crate::commands::completions::CompletionShell;
use crate::config::ServerConfig;

/// CLI arguments for the MCP server.
#[derive(Parser)]
#[command(
    name = "sonarr-mcp",
    about = "MCP server exposing the Sonarr API",
    version
)]
pub(crate) struct Args {
    /// Optional subcommand. When omitted, the MCP server runs.
    #[command(subcommand)]
    pub command: Option<Command>,

    /// Path to config.toml.
    #[arg(long, value_name = "PATH")]
    pub config: Option<std::path::PathBuf>,

    /// Logging verbosity: `-v` warn, `-vv` info, `-vvv` debug, `-vvvv` trace;
    /// `-q` silences output. When passed, overrides the configured
    /// `log.level`, which defaults to info; `RUST_LOG` still overrides
    /// everything.
    #[command(flatten)]
    pub verbosity: Verbosity,

    /// Override the upstream base URL.
    #[arg(long)]
    pub base_url: Option<String>,

    /// Override the API key.
    #[arg(long)]
    pub api_key: Option<String>,

    /// Allow only tools explicitly annotated as read-only.
    #[arg(long)]
    pub read_only: bool,
}

/// Subcommands for the MCP server binary.
#[derive(Subcommand)]
pub(crate) enum Command {
    /// Generate a shell completion script (bash, elvish, fish, nushell,
    /// powershell, zsh).
    Completions {
        /// Shell to generate the completion script for.
        shell: CompletionShell,
    },
    /// Generate man pages for the server and all subcommands into `OUT_DIR`.
    Man {
        /// Directory to write the generated man pages into (created if missing).
        out_dir: std::path::PathBuf,
    },
}

/// The core configuration overrides carried by the command-line flags.
pub(crate) fn config_overrides(args: &Args) -> sonarr_core::ConfigOverrides {
    sonarr_core::ConfigOverrides {
        config_path: args.config.clone(),
        base_url: args.base_url.clone(),
        api_key: args.api_key.as_deref().map(sonarr_core::SecretString::from),
    }
}

/// Applies the MCP-only CLI flags onto a loaded [`ServerConfig`].
pub(crate) fn apply_cli_overrides(config: &mut ServerConfig, args: &Args) {
    if args.read_only {
        config.mcp.read_only = true;
    }
}

/// Builds an authenticated [`SonarrClient`](sonarr_core::SonarrClient) from
/// config (eager; no login flow).
///
/// # Errors
///
/// Returns the configuration error of
/// [`SonarrClient::from_config`](sonarr_core::SonarrClient::from_config).
pub(crate) fn create_api_client(
    config: &ServerConfig,
) -> sonarr_core::Result<sonarr_core::SonarrClient> {
    sonarr_core::SonarrClient::from_config(&config.core)
}
