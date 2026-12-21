//! The parsed command line: global options and the selected command.
//!
//! The `clap` tree itself is built by [`crate::tree`] from the operation
//! catalogue; these types give each leaf its arguments and read the matches
//! back.

use std::path::PathBuf;

use clap::{Args, FromArgMatches as _, Subcommand};
use clap_verbosity_flag::Verbosity;

#[cfg(feature = "v5")]
use crate::commands::statistics;
use crate::commands::{
    auto_tagging, backup, blocklist, calendar, command, completions, custom_format, delay_profile,
    episode, episodefile, exclusion, history, import, language_profiles, logs, provider,
    quality_definition, quality_profiles, queue, release, release_profile, remote_path_mapping,
    rootfolder, series, settings, system, tag, wanted,
};
use crate::output::OutputFormat;

/// A parsed `sonarr` command line.
pub(crate) struct Cli {
    /// The options every command takes.
    pub(crate) globals: Globals,
    /// The selected command and its arguments.
    pub(crate) command: Command,
    /// The selected subcommand path, such as `series delete`.
    pub(crate) path: String,
}

impl Cli {
    /// The `sonarr` command tree.
    pub(crate) fn command() -> clap::Command {
        crate::tree::command()
    }

    /// Parses `argv`, program name first.
    pub(crate) fn try_parse_from<I, T>(argv: I) -> Result<Self, clap::Error>
    where
        I: IntoIterator<Item = T>,
        T: Into<std::ffi::OsString> + Clone,
    {
        let mut tree = Self::command();
        let parsed = tree.try_get_matches_from_mut(argv)?;
        let read = |matches: &clap::ArgMatches| {
            Ok(Self {
                globals: Globals::from_arg_matches(matches)?,
                command: Command::from_arg_matches(matches)?,
                path: crate::tree::path(matches),
            })
        };
        read(&parsed).map_err(|error: clap::Error| error.format(&mut tree))
    }
}

/// Options accepted before or after any subcommand.
#[derive(Args)]
#[command(next_help_heading = "Global options")]
pub(crate) struct Globals {
    /// Output format [default: table].
    ///
    /// A command that prints only JSON defaults to json and refuses table
    /// and csv.
    #[arg(short, long, global = true, value_name = "FORMAT")]
    pub(crate) output: Option<OutputFormat>,

    #[arg(
        long,
        global = true,
        value_name = "PATH",
        help = "Path to config.toml [env: SONARR_CONFIG]"
    )]
    pub(crate) config: Option<PathBuf>,

    #[arg(
        long,
        global = true,
        value_name = "URL",
        help = "Sonarr base URL, such as http://localhost:8989 [env: SONARR_BASE_URL]"
    )]
    pub(crate) base_url: Option<String>,

    #[arg(
        long,
        global = true,
        value_name = "KEY",
        help = "Sonarr API key [env: SONARR_API_KEY]",
        long_help = "Sonarr API key [env: SONARR_API_KEY]\n\nPrefer the environment variable or the config file: a flag shows up in process listings."
    )]
    pub(crate) api_key: Option<String>,

    #[command(flatten)]
    pub(crate) verbosity: Verbosity,

    /// Run a destructive command without asking.
    ///
    /// Without a terminal to ask on, a destructive command refuses to run
    /// unless this is given.
    #[arg(short, long, global = true)]
    pub(crate) yes: bool,
}

/// The subcommands of a group with only a `list` operation.
#[derive(Clone, Copy, Subcommand)]
pub(crate) enum ListCommand {
    /// List them.
    List,
}

#[derive(Subcommand)]
pub(crate) enum Command {
    /// The episode calendar.
    Calendar {
        #[command(subcommand)]
        command: calendar::CalendarCommand,
    },
    /// Show server status (shortcut for `system status`).
    Status,
    /// Manage the series library.
    Series {
        #[command(subcommand)]
        command: series::SeriesCommand,
    },
    /// Inspect episodes.
    Episodes {
        #[command(subcommand)]
        command: episode::EpisodeCommand,
    },
    /// Inspect and delete episode files.
    EpisodeFiles {
        #[command(subcommand)]
        command: episodefile::EpisodeFileCommand,
    },
    /// Server status, health, and disk space.
    System {
        #[command(subcommand)]
        command: system::SystemCommand,
    },
    /// Inspect scheduled tasks.
    Tasks {
        #[command(subcommand)]
        command: system::TaskCommand,
    },
    /// Read log entries and log files.
    Logs {
        #[command(subcommand)]
        command: logs::LogsCommand,
    },
    /// Read and write quality profiles.
    QualityProfiles {
        #[command(subcommand)]
        command: quality_profiles::QualityProfilesCommand,
    },
    /// Read language profiles (Sonarr v3 only).
    LanguageProfiles {
        #[command(subcommand)]
        command: language_profiles::LanguageProfilesCommand,
    },
    /// Manage root folders.
    RootFolders {
        #[command(subcommand)]
        command: rootfolder::RootFolderCommand,
    },
    /// Manage tags.
    Tags {
        #[command(subcommand)]
        command: tag::TagCommand,
    },
    /// List, delete and restore backups.
    Backups {
        #[command(subcommand)]
        command: backup::BackupCommand,
    },
    /// Available application updates.
    Updates {
        #[command(subcommand)]
        command: ListCommand,
    },
    /// The languages Sonarr recognizes.
    Languages {
        #[command(subcommand)]
        command: ListCommand,
    },
    /// Indexer flags.
    IndexerFlags {
        #[command(subcommand)]
        command: ListCommand,
    },
    /// Missing and cutoff-unmet episodes.
    Wanted {
        #[command(subcommand)]
        command: wanted::WantedCommand,
    },
    /// Inspect and act on the download queue.
    Queue {
        #[command(subcommand)]
        command: queue::QueueCommand,
    },
    /// Grab/import/failure history.
    History {
        #[command(subcommand)]
        command: history::HistoryCommand,
    },
    /// Library-wide counts (Sonarr v5).
    #[cfg(feature = "v5")]
    Statistics {
        #[command(subcommand)]
        command: statistics::StatisticsCommand,
    },
    /// View and clear the blocklist.
    Blocklist {
        #[command(subcommand)]
        command: blocklist::BlocklistCommand,
    },
    /// Trigger and monitor Sonarr commands.
    Commands {
        #[command(subcommand)]
        command: command::CommandCommand,
    },
    /// Search indexers, grab releases and parse release titles.
    Releases {
        #[command(subcommand)]
        command: release::ReleaseCommand,
    },
    /// Manually import files Sonarr could not import automatically.
    ManualImport {
        #[command(subcommand)]
        command: import::ManualCommand,
    },
    /// Read, test, and delete indexers.
    Indexers {
        #[command(subcommand)]
        command: provider::IndexerCommand,
    },
    /// Read, test, and delete download clients.
    DownloadClients {
        #[command(subcommand)]
        command: provider::DownloadClientCommand,
    },
    /// Read, test, and delete notification connections.
    Notifications {
        #[command(subcommand)]
        command: provider::NotificationCommand,
    },
    /// Read, test, and delete import-list providers.
    ImportLists {
        #[command(subcommand)]
        command: provider::ImportListCommand,
    },
    /// Read, test, and delete metadata providers.
    Metadata {
        #[command(subcommand)]
        command: provider::MetadataCommand,
    },
    /// Read and manage import-list exclusions.
    Exclusions {
        #[command(subcommand)]
        command: exclusion::ExclusionCommand,
    },
    /// Read and write custom formats.
    CustomFormats {
        #[command(subcommand)]
        command: custom_format::CustomFormatCommand,
    },
    /// Read and write auto-tagging rules.
    AutoTagging {
        #[command(subcommand)]
        command: auto_tagging::AutoTaggingCommand,
    },
    /// Manage download-client remote path mappings.
    RemotePathMappings {
        #[command(subcommand)]
        command: remote_path_mapping::RemotePathMappingCommand,
    },
    /// Read and replace Sonarr's settings: naming, media management,
    /// indexer, download-client and import-list.
    Settings {
        #[command(subcommand)]
        command: settings::SettingsCommand,
    },
    /// Read and write download delay profiles.
    DelayProfiles {
        #[command(subcommand)]
        command: delay_profile::DelayProfileCommand,
    },
    /// Read and write release profiles.
    ReleaseProfiles {
        #[command(subcommand)]
        command: release_profile::ReleaseProfileCommand,
    },
    /// Read and replace quality definitions.
    QualityDefinitions {
        #[command(subcommand)]
        command: quality_definition::QualityDefinitionCommand,
    },
    /// Generate a shell completion script (bash, elvish, fish, nushell,
    /// powershell, zsh).
    Completions {
        /// Shell to generate the completion script for.
        shell: completions::CompletionShell,
    },
    /// Generate man pages for the CLI and all subcommands into `OUT_DIR`.
    Man {
        /// Directory to write the generated man pages into (created if missing).
        out_dir: PathBuf,
    },
}
