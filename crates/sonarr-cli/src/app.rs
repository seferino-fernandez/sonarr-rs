//! The CLI entry points: parse the command line, read input, build the client and dispatch.

use std::ffi::OsString;
use std::io::{BufWriter, Read, Write};
use std::process::ExitCode;

use sonarr_catalog::Operation as _;
use sonarr_core::SonarrClient;
use sonarr_core::env::{Env, SystemEnv};

use crate::cli::{Cli, Command, ListCommand};
#[cfg(feature = "v5")]
use crate::commands::statistics;
use crate::commands::{
    auto_tagging, backup, blocklist, calendar, command, completions, custom_format, delay_profile,
    episode, episodefile, exclusion, history, import, indexer_flag, language, language_profiles,
    logs, man, provider, quality_definition, quality_profiles, queue, release, release_profile,
    remote_path_mapping, rootfolder, series, settings, system, tag, update, wanted,
};
use crate::error::{CliError, Result};
use crate::logging;
use crate::output::format::{Zone, in_zone};
use crate::output::{self, Out, Outcome, OutputFormat};
use crate::streams::{Input, Output, Stdio};
use crate::utils::{client, confirm};

/// How much output is gathered before it is written to stdout. JSON of a large
/// library is several megabytes, so the default 8 KiB costs many small writes.
const STDOUT_BUFFER_BYTES: usize = 65_536;

/// The `sonarr` command tree, for shell completion and documentation tools.
///
/// # Examples
///
/// ```
/// let command = sonarr_cli::command();
/// assert_eq!(command.get_name(), "sonarr");
/// assert!(command.find_subcommand("series").is_some());
/// ```
pub fn command() -> clap::Command {
    crate::tree::command()
}

/// Runs `sonarr` with `argv` (program name first) against the given standard
/// streams and returns the exit status.
///
/// Exit status 0 is success, including a stdout reader that went away; 1 a
/// runtime failure; 2 a usage error; 3 a check that reported a failure; 4 work
/// Sonarr queued and runs in the background.
///
/// A destructive command asks on `err` and reads the answer from `stdin` when
/// `stdin` is a terminal; otherwise it needs `--yes`.
///
/// Configuration environment variables come from the process; see
/// [`run_with_env`] to supply them. Proxy variables are always read from the
/// process, and log lines go to the process's stderr because the tracing
/// subscriber is process-wide.
///
/// # Panics
///
/// Panics when a command that calls Sonarr runs inside an existing Tokio
/// runtime: it starts its own current-thread runtime. `completions` and `man`
/// start none.
///
/// # Examples
///
/// Writing a completion script needs no configuration or server:
///
/// ```
/// use std::process::ExitCode;
///
/// let (mut out, mut err) = (Vec::new(), Vec::new());
/// let status = sonarr_cli::run(
///     ["sonarr", "completions", "bash"],
///     &mut out,
///     &mut err,
///     &mut &b""[..],
/// );
///
/// assert_eq!(status, ExitCode::SUCCESS);
/// assert!(String::from_utf8(out)?.contains("sonarr"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn run<I, T>(
    argv: I,
    out: &mut impl Output,
    err: &mut impl Output,
    stdin: &mut impl Input,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    run_with_env(argv, &SystemEnv, out, err, stdin)
}

/// Runs `sonarr` like [`run`], reading configuration, `RUST_LOG` and the
/// `NO_COLOR`, `CLICOLOR`, `CLICOLOR_FORCE`, `TERM` and `TZ` presentation
/// variables from `env`.
///
/// # Panics
///
/// Panics when a command that calls Sonarr runs inside an existing Tokio
/// runtime, as [`run`] does.
pub fn run_with_env<I, T>(
    argv: I,
    env: &impl Env,
    out: &mut impl Output,
    err: &mut impl Output,
    stdin: &mut impl Input,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let backend = Backend {
        env,
        client: None,
        streams: Streams::of(err, stdin),
    };
    run_inner(argv, backend, out, err, stdin)
}

/// Runs `sonarr` like [`run_with_env`], sending every request through `client`.
///
/// No configuration is read, so `--config`, `--base-url` and `--api-key` have
/// no effect, and the log level comes from `-v`/`-q` alone. Meant for tests
/// that answer requests from an in-memory transport.
///
/// # Panics
///
/// Panics when a command that calls Sonarr runs inside an existing Tokio
/// runtime, as [`run`] does.
#[doc(hidden)]
pub fn run_with_client<I, T>(
    argv: I,
    env: &impl Env,
    client: SonarrClient,
    stdio: Stdio<'_, impl Output, impl Output, impl Input>,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let Stdio { out, err, stdin } = stdio;
    let backend = Backend {
        env,
        client: Some(client),
        streams: Streams::of(err, stdin),
    };
    run_inner(argv, backend, out, err, stdin)
}

/// Where configuration and presentation variables come from, the client to
/// use instead of one built from configuration, and which streams are
/// terminals.
struct Backend<'e, E> {
    env: &'e E,
    client: Option<SonarrClient>,
    streams: Streams,
}

fn run_inner<I, T>(
    argv: I,
    backend: Backend<'_, impl Env>,
    out: &mut impl Output,
    err: &mut impl Output,
    stdin: &mut impl Input,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let cli = match Cli::try_parse_from(argv) {
        Ok(cli) => cli,
        Err(error) => return usage(&error, backend.env, out, err),
    };
    let is_terminal = out.is_terminal();
    let zone = Zone::from_env(backend.env);
    let mut buffered = BufWriter::with_capacity(STDOUT_BUFFER_BYTES, out);
    let result = {
        let mut stdout = Out::for_stream(&mut buffered, is_terminal, backend.env);
        in_zone(zone, || execute(&cli, backend, &mut stdout, err, stdin))
    };
    // Whatever stdout holds is written before stderr reports why the command stopped.
    let flushed = buffered.flush();
    // A failed flush must not be retried when the buffer drops.
    let (_out, _unwritten) = buffered.into_parts();
    let result = match flushed {
        Err(error) => Err(CliError::Io(error)),
        Ok(()) => result,
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        // The reader went away (`... | head`): stop quietly, as a pipeline expects.
        Err(error) if error.is_broken_pipe() => ExitCode::SUCCESS,
        Err(error) => {
            let read_only =
                crate::tree::operation(&cli.path).is_some_and(|found| found.policy.read_only);
            // Nothing is left to report a failure to write stderr to.
            if let Err(_unreported) = error.report(read_only, err) {}
            ExitCode::from(error.exit_code())
        }
    }
}

/// Writes clap's usage error, help or version text and returns clap's exit code.
fn usage(
    error: &clap::Error,
    env: &impl Env,
    out: &mut impl Output,
    err: &mut impl Output,
) -> ExitCode {
    let code = ExitCode::from(u8::try_from(error.exit_code()).unwrap_or(2));
    let rendered = error.render();
    let written = if error.use_stderr() {
        let color = output::use_color(env, err.is_terminal());
        write_styled(err, &rendered, color)
    } else {
        let color = output::use_color(env, out.is_terminal());
        write_styled(out, &rendered, color)
    };
    match written {
        Ok(()) => code,
        Err(write_error) if write_error.kind() == std::io::ErrorKind::BrokenPipe => {
            ExitCode::SUCCESS
        }
        Err(_unreported) => ExitCode::FAILURE,
    }
}

fn write_styled(
    out: &mut impl Write,
    text: &clap::builder::StyledStr,
    color: bool,
) -> std::io::Result<()> {
    if color {
        write!(out, "{}", text.ansi())?;
    } else {
        write!(out, "{text}")?;
    }
    out.flush()
}

/// Whether the standard streams are terminals.
#[derive(Clone, Copy)]
struct Streams {
    stderr_is_terminal: bool,
    stdin_is_terminal: bool,
}

impl Streams {
    fn of(err: &impl Output, stdin: &impl Input) -> Self {
        Self {
            stderr_is_terminal: err.is_terminal(),
            stdin_is_terminal: stdin.is_terminal(),
        }
    }
}

/// The format to write in. A command the catalogue shows only as JSON
/// defaults to JSON and refuses a table or CSV before anything is read or
/// sent.
fn output_format(cli: &Cli) -> Result<OutputFormat> {
    let json_only = crate::tree::operation(&cli.path).is_some_and(|found| found.json_only);
    match (json_only, cli.globals.output) {
        (true, None | Some(OutputFormat::Json)) => Ok(OutputFormat::Json),
        (true, Some(requested)) => Err(CliError::Usage(format!(
            "this command prints only JSON; use --output json instead of --output {}",
            requested.name()
        ))),
        (false, requested) => Ok(requested.unwrap_or(OutputFormat::Table)),
    }
}

fn execute(
    cli: &Cli,
    backend: Backend<'_, impl Env>,
    out: &mut Out<'_>,
    err: &mut dyn Write,
    stdin: &mut dyn Read,
) -> Result<()> {
    let format = output_format(cli)?;
    // Completion scripts and man pages need no input, config, client or runtime.
    if let Command::Completions { shell } = &cli.command {
        return output::outcome::emit(completions::run(*shell, command()), format, out, err);
    }
    if let Command::Man { out_dir } = &cli.command {
        return man::run(command(), out_dir);
    }
    // Input is read and validated, and a destructive command confirmed,
    // before configuration is read, so neither touches config or Sonarr.
    let prepared = prepare(&cli.command, stdin)?;
    if prepared.needs_confirmation() {
        confirm::confirm(
            &cli.path,
            cli.globals.yes,
            backend.streams.stdin_is_terminal,
            stdin,
            err,
        )?;
    }
    let (client, configured_level) = match backend.client {
        Some(client) => (client, None),
        None => client::load(
            backend.env,
            cli.globals.config.as_deref(),
            cli.globals.base_url.as_deref(),
            cli.globals.api_key.as_deref(),
        )?,
    };
    let level = logging::level(cli.globals.verbosity, configured_level.as_deref(), err)?;
    logging::init(
        logging::filter(level, backend.env),
        logging::ansi(backend.streams.stderr_is_terminal, backend.env),
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let outcome = runtime.block_on(dispatch(prepared, &client, format))?;
    output::outcome::emit(outcome, format, out, err)
}

/// Sends a prepared command to Sonarr and returns what to render.
#[expect(
    clippy::cognitive_complexity,
    reason = "a flat dispatch table with one arm per command"
)]
async fn dispatch<'a>(
    prepared: Prepared<'a>,
    client: &SonarrClient,
    output: OutputFormat,
) -> Result<Outcome<'a>> {
    match prepared {
        Prepared::Calendar(request) => calendar::run(request, client).await,
        Prepared::Backups(request) => backup::run(request, client).await,
        Prepared::ManualImport(request) => import::run(request, client).await,
        Prepared::Series(request) => series::run(request, client).await,
        Prepared::EpisodeFiles(request) => episodefile::run(request, client).await,
        Prepared::QualityProfiles(request) => quality_profiles::run(request, client).await,
        Prepared::Indexers(request) => provider::run(request, client).await,
        Prepared::DownloadClients(request) => provider::run(request, client).await,
        Prepared::Notifications(request) => provider::run(request, client).await,
        Prepared::ImportLists(request) => provider::run(request, client).await,
        Prepared::Metadata(request) => provider::run(request, client).await,
        Prepared::Exclusions(request) => exclusion::run(request, client).await,
        Prepared::CustomFormats(request) => custom_format::run(request, client).await,
        Prepared::AutoTagging(request) => auto_tagging::run(request, client).await,
        Prepared::Settings(request) => settings::run(request, client).await,
        Prepared::DelayProfiles(request) => delay_profile::run(request, client).await,
        Prepared::ReleaseProfiles(request) => release_profile::run(request, client).await,
        Prepared::QualityDefinitions(request) => quality_definition::run(request, client).await,
        Prepared::Other(command) => run_command(command, client, output).await,
    }
}

/// A command with its input already read and validated, ready to send.
enum Prepared<'a> {
    Calendar(calendar::Request),
    Backups(backup::Request),
    ManualImport(import::Request),
    Series(series::Request<'a>),
    EpisodeFiles(episodefile::Request<'a>),
    QualityProfiles(quality_profiles::Request<'a>),
    Indexers(provider::Request<'a, sonarr_core::client::providers::Indexer>),
    DownloadClients(provider::Request<'a, sonarr_core::client::providers::DownloadClient>),
    Notifications(provider::Request<'a, sonarr_core::client::providers::Notification>),
    ImportLists(provider::Request<'a, sonarr_core::client::providers::ImportList>),
    Metadata(provider::Request<'a, sonarr_core::client::providers::Metadata>),
    Exclusions(exclusion::Request<'a>),
    CustomFormats(custom_format::Request<'a>),
    AutoTagging(auto_tagging::Request<'a>),
    Settings(settings::Request<'a>),
    DelayProfiles(delay_profile::Request<'a>),
    ReleaseProfiles(release_profile::Request<'a>),
    QualityDefinitions(quality_definition::Request<'a>),
    /// A command whose module reads no JSON input.
    Other(&'a Command),
}

impl Prepared<'_> {
    /// Whether a destructive command asks before this run of it. Only
    /// `series update` decides that per run; every other one always asks.
    fn needs_confirmation(&self) -> bool {
        if let Self::Series(series::Request::Update(params)) = self {
            sonarr_catalog::ops::series::Update::needs_confirmation(params)
        } else {
            true
        }
    }
}

/// Reads and validates input for `command`, from `stdin` when its source is `-`.
/// The only caller of each module's `prepare`, and it runs before configuration is read.
fn prepare<'a>(command: &'a Command, stdin: &mut dyn Read) -> Result<Prepared<'a>> {
    match command {
        Command::Calendar {
            command: calendar::CalendarCommand::List(args),
        } => calendar::prepare(args).map(Prepared::Calendar),
        Command::Backups { command } => backup::prepare(command).map(Prepared::Backups),
        Command::ManualImport { command } => {
            import::prepare(command, stdin).map(Prepared::ManualImport)
        }
        Command::Series { command } => series::prepare(command, stdin).map(Prepared::Series),
        Command::EpisodeFiles { command } => {
            episodefile::prepare(command, stdin).map(Prepared::EpisodeFiles)
        }
        Command::QualityProfiles { command } => {
            quality_profiles::prepare(command, stdin).map(Prepared::QualityProfiles)
        }
        Command::Indexers { command } => provider::prepare(command, stdin).map(Prepared::Indexers),
        Command::DownloadClients { command } => {
            provider::prepare(command, stdin).map(Prepared::DownloadClients)
        }
        Command::Notifications { command } => {
            provider::prepare(command, stdin).map(Prepared::Notifications)
        }
        Command::ImportLists { command } => {
            provider::prepare(command, stdin).map(Prepared::ImportLists)
        }
        Command::Metadata { command } => provider::prepare(command, stdin).map(Prepared::Metadata),
        Command::Exclusions { command } => {
            exclusion::prepare(command, stdin).map(Prepared::Exclusions)
        }
        Command::CustomFormats { command } => {
            custom_format::prepare(command, stdin).map(Prepared::CustomFormats)
        }
        Command::AutoTagging { command } => {
            auto_tagging::prepare(command, stdin).map(Prepared::AutoTagging)
        }
        Command::Settings { command } => settings::prepare(command, stdin).map(Prepared::Settings),
        Command::DelayProfiles { command } => {
            delay_profile::prepare(command, stdin).map(Prepared::DelayProfiles)
        }
        Command::ReleaseProfiles { command } => {
            release_profile::prepare(command, stdin).map(Prepared::ReleaseProfiles)
        }
        Command::QualityDefinitions { command } => {
            quality_definition::prepare(command, stdin).map(Prepared::QualityDefinitions)
        }
        other @ (Command::Status
        | Command::Episodes { .. }
        | Command::System { .. }
        | Command::Tasks { .. }
        | Command::Logs { .. }
        | Command::LanguageProfiles { .. }
        | Command::RootFolders { .. }
        | Command::Tags { .. }
        | Command::Updates { .. }
        | Command::Languages { .. }
        | Command::IndexerFlags { .. }
        | Command::Wanted { .. }
        | Command::Queue { .. }
        | Command::History { .. }
        | Command::Blocklist { .. }
        | Command::Commands { .. }
        | Command::Releases { .. }
        | Command::RemotePathMappings { .. }
        | Command::Completions { .. }
        | Command::Man { .. }) => Ok(Prepared::Other(other)),
        #[cfg(feature = "v5")]
        other @ Command::Statistics { .. } => Ok(Prepared::Other(other)),
    }
}

/// Runs a command that reads no JSON input.
#[expect(
    clippy::cognitive_complexity,
    reason = "a flat dispatch table with one arm per command"
)]
async fn run_command<'a>(
    command: &'a Command,
    client: &SonarrClient,
    output: OutputFormat,
) -> Result<Outcome<'a>> {
    match command {
        Command::Status => system::run_status(client, output).await,
        Command::Episodes { command } => episode::run(command, client).await,
        Command::System { command } => system::run(command, client, output).await,
        Command::Tasks { command } => system::run_tasks(command, client).await,
        Command::Logs { command } => logs::run(command, client).await,
        Command::LanguageProfiles { command } => language_profiles::run(command, client).await,
        Command::RootFolders { command } => rootfolder::run(command, client).await,
        Command::Tags { command } => tag::run(command, client).await,
        Command::Updates {
            command: ListCommand::List,
        } => update::run(client).await,
        Command::Languages {
            command: ListCommand::List,
        } => language::run(client).await,
        Command::IndexerFlags {
            command: ListCommand::List,
        } => indexer_flag::run(client).await,
        Command::Wanted { command } => wanted::run(command, client).await,
        Command::Queue { command } => queue::run(command, client).await,
        Command::History { command } => history::run(command, client).await,
        #[cfg(feature = "v5")]
        Command::Statistics {
            command: statistics::StatisticsCommand::Get(args),
        } => statistics::run(args, client).await,
        Command::Blocklist { command } => blocklist::run(command, client).await,
        Command::Commands {
            command: subcommand,
        } => command::run(subcommand, client).await,
        Command::Releases { command } => release::run(command, client).await,
        Command::RemotePathMappings { command } => remote_path_mapping::run(command, client).await,
        // Read in [`prepare`] and sent by [`dispatch`]; `completions` and `man`
        // return before any client is built.
        Command::Calendar { .. }
        | Command::Backups { .. }
        | Command::ManualImport { .. }
        | Command::Series { .. }
        | Command::EpisodeFiles { .. }
        | Command::QualityProfiles { .. }
        | Command::Indexers { .. }
        | Command::DownloadClients { .. }
        | Command::Notifications { .. }
        | Command::ImportLists { .. }
        | Command::Metadata { .. }
        | Command::Exclusions { .. }
        | Command::CustomFormats { .. }
        | Command::AutoTagging { .. }
        | Command::Settings { .. }
        | Command::DelayProfiles { .. }
        | Command::ReleaseProfiles { .. }
        | Command::QualityDefinitions { .. }
        | Command::Completions { .. }
        | Command::Man { .. } => Err(CliError::not_sent_here()),
    }
}
