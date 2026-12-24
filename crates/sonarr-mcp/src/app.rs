//! Process entry: parses arguments, loads configuration, starts logging and serves stdio.

use std::io::stderr;
use std::process::ExitCode;

use clap::{CommandFactory, Parser};
use clap_complete::CompleteEnv;
use tracing::{Level, Metadata};
use tracing_subscriber::filter::{EnvFilter, LevelFilter, filter_fn};
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;

use crate::commands::{completions, man};
use crate::config::ServerConfig;
use crate::shared::{self, Args, Command};
use crate::stdio;

/// Log level when neither `-v`/`-q` nor `SONARR_LOG_LEVEL`/`log.level` sets one.
const DEFAULT_LOG_LEVEL: LevelFilter = LevelFilter::INFO;

/// Runs the `sonarr-mcp` process: answers a shell's completion request,
/// writes completions or man pages, or loads configuration and serves MCP
/// on standard input and output until the client disconnects.
///
/// A configuration failure is reported on standard error and returned as
/// exit status 1.
///
/// # Errors
///
/// Returns an error when man pages cannot be written, when a global
/// `tracing` subscriber is already installed, or when serving stdio fails.
pub async fn run() -> anyhow::Result<ExitCode> {
    // Dynamic completions: `COMPLETE=<shell> sonarr-mcp`. A no-op for normal runs; exits
    // the process when handling a completion request, so it must precede any stdout use.
    CompleteEnv::with_factory(Args::command).complete();

    let args = Args::parse();

    // Static completion scripts need no config, so emit and return early.
    if let Some(Command::Completions { shell }) = &args.command {
        completions::run(*shell, Args::command());
        return Ok(ExitCode::SUCCESS);
    }

    // Man pages need no config, so emit and return early.
    if let Some(Command::Man { out_dir }) = &args.command {
        man::run(Args::command(), out_dir)?;
        return Ok(ExitCode::SUCCESS);
    }

    let mut config = match ServerConfig::load(shared::config_overrides(&args)) {
        Ok(config) => config,
        Err(error) => return Ok(config_failure(&error)),
    };

    // Level precedence: `RUST_LOG` > `-v`/`-q` > configured level > info.
    let env_filter = EnvFilter::try_from_default_env().ok();
    let level = if env_filter.is_some() {
        None
    } else if args.verbosity.is_present() {
        Some(Ok(args.verbosity.tracing_level_filter()))
    } else {
        Some(configured_level(config.core.log_level.as_deref()))
    };
    let level_filter = match level {
        Some(Ok(level) | Err(level)) => level,
        None => DEFAULT_LOG_LEVEL,
    };
    let filter = env_filter.unwrap_or_else(|| EnvFilter::new(filter_directives(level_filter)));
    tracing_subscriber::registry()
        .with(filter)
        .with(filter_fn(is_loggable))
        .with(tracing_subscriber::fmt::layer().with_writer(stderr))
        .try_init()
        .map_err(|error| anyhow::anyhow!("cannot install the log subscriber: {error}"))?;
    if let Some(Err(_)) = level {
        tracing::warn!("{}", INVALID_LEVEL_WARNING);
    }

    shared::apply_cli_overrides(&mut config, &args);

    let api_client = match shared::create_api_client(&config) {
        Ok(client) => client,
        Err(error) => return Ok(config_failure(&error)),
    };

    tracing::info!(read_only = config.mcp.read_only, "sonarr-mcp starting");

    stdio::serve(&config, api_client).await?;
    Ok(ExitCode::SUCCESS)
}

/// The warning logged once when the configured level is not a level. The
/// value is not echoed: a mistyped secret could land in this setting.
const INVALID_LEVEL_WARNING: &str =
    "ignoring the invalid configured log level (SONARR_LOG_LEVEL or log.level); using info";

/// The filter directives for `level`: this crate and the core client only.
fn filter_directives(level: LevelFilter) -> String {
    format!("sonarr_core={level},sonarr_mcp={level}")
}

/// Whether an event may be logged at all, whatever `RUST_LOG` asks for. Below
/// `info` the MCP library logs whole messages, and tool arguments and results
/// can hold credentials.
fn is_loggable(metadata: &Metadata<'_>) -> bool {
    !metadata.target().starts_with("rmcp") || *metadata.level() <= Level::INFO
}

/// Reports a configuration failure as one `sonarr-mcp: <public message>` line
/// on stderr, then exit status 1.
#[expect(
    clippy::print_stderr,
    reason = "a configuration failure is reported before or without logging, so stderr is the only channel"
)]
fn config_failure(error: &sonarr_core::Error) -> ExitCode {
    eprintln!("{}", config_failure_line(error));
    ExitCode::FAILURE
}

fn config_failure_line(error: &sonarr_core::Error) -> String {
    format!("sonarr-mcp: {}", error.public_message())
}

/// The configured level, [`DEFAULT_LOG_LEVEL`] when none is set, or
/// `Err(DEFAULT_LOG_LEVEL)` when the configured one is not a level.
fn configured_level(configured: Option<&str>) -> Result<LevelFilter, LevelFilter> {
    configured.map_or(Ok(DEFAULT_LOG_LEVEL), |level| {
        level.trim().parse().map_err(|_error| DEFAULT_LOG_LEVEL)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonarr_core::error::ConfigError;

    #[test]
    fn a_configured_level_is_used_and_an_invalid_one_falls_back_to_info() {
        assert_eq!(configured_level(None), Ok(LevelFilter::INFO));
        assert_eq!(configured_level(Some(" debug ")), Ok(LevelFilter::DEBUG));
        assert_eq!(configured_level(Some("WARN")), Ok(LevelFilter::WARN));
        assert_eq!(configured_level(Some("SENTINEL")), Err(LevelFilter::INFO));
        assert!(!INVALID_LEVEL_WARNING.contains("SENTINEL"));
        assert!(INVALID_LEVEL_WARNING.ends_with("using info"));
    }

    #[test]
    fn the_filter_names_only_this_crate_and_the_core_client() {
        assert_eq!(
            filter_directives(LevelFilter::DEBUG),
            "sonarr_core=debug,sonarr_mcp=debug"
        );
    }

    #[test]
    fn a_config_failure_line_is_the_binary_name_and_the_public_message() {
        let error = sonarr_core::Error::Config(ConfigError::InvalidEnv {
            var: "SONARR_MCP_READ_ONLY",
            reason: "expected true or false",
        });
        assert_eq!(
            config_failure_line(&error),
            "sonarr-mcp: invalid SONARR_MCP_READ_ONLY: expected true or false"
        );
        assert_eq!(config_failure(&error), ExitCode::FAILURE);
    }
}
