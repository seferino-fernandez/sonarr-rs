//! Log lines on stderr: which level, which crates, and whether in colour.

use std::io::Write;

use clap_verbosity_flag::Verbosity;
use sonarr_core::env::Env;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::LevelFilter;

/// The level when neither a flag nor configuration sets one.
const DEFAULT_LEVEL: LevelFilter = LevelFilter::ERROR;

/// The log level: `-v`/`-q` first, then the configured level, then
/// [`DEFAULT_LEVEL`]. A configured level that does not parse is reported on
/// `err` and ignored. The value is not echoed: a mistyped secret could land in
/// this setting.
pub(crate) fn level(
    verbosity: Verbosity,
    configured: Option<&str>,
    err: &mut dyn Write,
) -> std::io::Result<LevelFilter> {
    if verbosity.is_present() {
        return Ok(verbosity.tracing_level_filter());
    }
    let Some(configured) = configured else {
        return Ok(DEFAULT_LEVEL);
    };
    if let Ok(level) = configured.trim().parse::<LevelFilter>() {
        return Ok(level);
    }
    writeln!(
        err,
        "sonarr: warning: ignoring the invalid configured log level; expected off, error, warn, info, debug or trace"
    )?;
    Ok(DEFAULT_LEVEL)
}

/// The filter for `level`: this client's crates only, unless `RUST_LOG`
/// (read from `env`) says otherwise.
pub(crate) fn filter(level: LevelFilter, env: &impl Env) -> EnvFilter {
    env.get("RUST_LOG")
        .and_then(|directives| EnvFilter::try_new(directives).ok())
        .unwrap_or_else(|| EnvFilter::new(format!("sonarr_core={level},sonarr_cli={level}")))
}

/// Whether log lines are coloured: only on a terminal, and never with
/// `NO_COLOR` set.
pub(crate) fn ansi(stderr_is_terminal: bool, env: &impl Env) -> bool {
    stderr_is_terminal && env.get("NO_COLOR").is_none_or(|value| value.is_empty())
}

/// Installs the process-wide subscriber that writes to stderr.
///
/// An earlier in-process run may have installed one already; it is kept.
pub(crate) fn init(filter: EnvFilter, ansi: bool) {
    let _already_installed = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(ansi)
        .with_writer(std::io::stderr)
        .try_init();
}

#[cfg(test)]
mod tests {
    use sonarr_core::env::MapEnv;

    use super::*;

    fn resolve(verbose: u8, quiet: u8, configured: Option<&str>) -> (LevelFilter, String) {
        let mut err = Vec::new();
        let level = level(Verbosity::new(verbose, quiet), configured, &mut err).unwrap();
        (level, String::from_utf8(err).unwrap())
    }

    #[test]
    fn a_flag_beats_the_configured_level() {
        assert_eq!(
            resolve(2, 0, Some("trace")),
            (LevelFilter::INFO, String::new())
        );
        assert_eq!(
            resolve(0, 1, Some("trace")),
            (LevelFilter::OFF, String::new())
        );
    }

    #[test]
    fn the_configured_level_beats_the_default() {
        assert_eq!(
            resolve(0, 0, Some("debug")),
            (LevelFilter::DEBUG, String::new())
        );
        assert_eq!(
            resolve(0, 0, Some(" WARN ")),
            (LevelFilter::WARN, String::new())
        );
        assert_eq!(resolve(0, 0, None), (LevelFilter::ERROR, String::new()));
    }

    #[test]
    fn an_invalid_configured_level_warns_once_and_falls_back() {
        let (level, warning) = resolve(0, 0, Some("bogus"));
        assert_eq!(level, LevelFilter::ERROR);
        assert_eq!(warning.matches("warning").count(), 1, "{warning}");
        assert!(!warning.contains("bogus"), "{warning}");
    }

    #[test]
    fn an_invalid_configured_level_is_not_read_when_a_flag_decides() {
        assert_eq!(
            resolve(1, 0, Some("bogus")),
            (LevelFilter::WARN, String::new())
        );
    }

    #[test]
    fn the_filter_names_only_this_clients_crates() {
        let filter = filter(LevelFilter::DEBUG, &MapEnv::new());
        assert_eq!(filter.to_string(), "sonarr_core=debug,sonarr_cli=debug");
    }

    #[test]
    fn rust_log_replaces_the_filter() {
        let env = MapEnv::new().with("RUST_LOG", "reqwest=trace");
        assert_eq!(
            filter(LevelFilter::DEBUG, &env).to_string(),
            "reqwest=trace"
        );
    }

    #[test]
    fn colour_needs_a_terminal_and_no_no_color() {
        let plain = MapEnv::new();
        assert!(ansi(true, &plain));
        assert!(!ansi(false, &plain));
        assert!(!ansi(true, &MapEnv::new().with("NO_COLOR", "1")));
        assert!(ansi(true, &MapEnv::new().with("NO_COLOR", "")));
    }
}
