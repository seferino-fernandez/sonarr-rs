//! `sonarr commands`: trigger and monitor Sonarr commands.

use std::slice;

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::commands;
use sonarr_core::SonarrClient;
use sonarr_core::models::{CommandResource, CommandStatus, CommandTrigger};
use sonarr_core::requests::CommandRequest;

use crate::output::detail::{DetailView, push_field};
use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flat, format, opt};
use crate::utils::queued::queue;

/// `commands` subcommands.
#[derive(Subcommand)]
pub(crate) enum CommandCommand {
    /// List active and recently-completed commands.
    List {
        /// Only commands with this status.
        #[arg(long)]
        status: Option<CommandStatus>,
        /// Only commands with this trigger (e.g. `manual` hides scheduled jobs).
        #[arg(long)]
        trigger: Option<CommandTrigger>,
        /// Only commands whose name contains this text (case-insensitive).
        #[arg(long)]
        name: Option<String>,
    },
    /// Show a single command by id.
    Get {
        /// Command id.
        id: sonarr_core::models::CommandId,
    },
    /// Cancel a queued/running command.
    Cancel {
        /// Command id.
        id: sonarr_core::models::CommandId,
    },
    /// Search for all monitored episodes of a series.
    SeriesSearch {
        /// Series id.
        #[arg(long)]
        series_id: sonarr_core::models::SeriesId,
    },
    /// Search for specific episodes.
    EpisodeSearch {
        /// Episode ids (comma-separated).
        #[arg(long, required = true, value_delimiter = ',', num_args = 1..)]
        episode_ids: Vec<sonarr_core::models::EpisodeId>,
    },
    /// Search for all monitored episodes of one season.
    SeasonSearch {
        /// Series id.
        #[arg(long)]
        series_id: sonarr_core::models::SeriesId,
        /// Season number.
        #[arg(long)]
        season: i32,
    },
    /// Search for all missing monitored episodes.
    MissingSearch,
    /// Search for all cutoff-unmet monitored episodes.
    CutoffSearch,
    /// Refresh series metadata (omit --series-id for all).
    Refresh {
        /// Series id (all series when omitted).
        #[arg(long)]
        series_id: Option<sonarr_core::models::SeriesId>,
    },
    /// Rescan series files from disk (omit --series-id for all).
    Rescan {
        /// Series id (all series when omitted).
        #[arg(long)]
        series_id: Option<sonarr_core::models::SeriesId>,
    },
    /// Trigger an immediate RSS sync.
    RssSync,
    /// Rename a series' files to match the naming config.
    Rename {
        /// Series id.
        #[arg(long)]
        series_id: sonarr_core::models::SeriesId,
    },
    /// Queue any Sonarr command by name (fire-and-forget; poll with `sonarr commands get`).
    ///
    /// Sonarr matches NAME case-insensitively and reads per-command fields from the
    /// top level of the body, next to `name`. There is no client-side allowlist; an
    /// unknown name is rejected by Sonarr. Examples (not a closed set): `Backup`,
    /// `CheckHealth`, `DownloadedEpisodesScan` (`path`, effectively required; optional
    /// `downloadClientId`, `importMode` = auto/move/copy), `RefreshMonitoredDownloads`,
    /// `ImportListSync` (optional `definitionId`), `RenameFiles` (`seriesId`, `files` =
    /// episode-file ids). For `ManualImport` prefer `sonarr manual-import commit`.
    Run {
        /// Command name, e.g. `Backup` or `DownloadedEpisodesScan`.
        #[arg(value_parser = crate::utils::validation::non_blank_command_name)]
        name: String,
        /// Per-command fields as an inline JSON object, e.g. '{"path":"/downloads/x"}'.
        #[arg(long, value_parser = parse_body)]
        body: Option<serde_json::Map<String, serde_json::Value>>,
    },
}

/// Parses `commands run --body` as a JSON object, so malformed JSON or a
/// non-object fails at argument parsing, before configuration or any request.
fn parse_body(value: &str) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    match serde_json::from_str(value) {
        Ok(serde_json::Value::Object(fields)) => Ok(fields),
        Ok(other) => Err(format!("body must be a JSON object, got {other}")),
        Err(error) => Err(format!("body is not valid JSON: {error}")),
    }
}

/// Runs a `commands` subcommand.
pub(crate) async fn run(
    command: &CommandCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    match command {
        CommandCommand::List {
            status,
            trigger,
            name,
        } => {
            let listed = apply_filters(
                commands::List::call(client, ()).await?,
                status.as_ref(),
                trigger.as_ref(),
                name.as_deref(),
            );
            Ok(Outcome::list(move |format, out| {
                render(&listed, format, out)
            }))
        }
        CommandCommand::Get { id } => {
            let found = commands::Get::call(client, *id).await?;
            Ok(Outcome::detail(move |format, out| {
                render_get(&found, format, out)
            }))
        }
        CommandCommand::Cancel { id } => {
            commands::Cancel::call(client, *id).await?;
            Ok(Outcome::Receipt(Receipt::with_ids(
                "cancel",
                "Command",
                &[*id],
            )))
        }
        CommandCommand::Run { name, body } => {
            queue::<commands::Run>(client, CommandRequest::new(name, body.clone())?).await
        }
        CommandCommand::SeriesSearch { series_id } => {
            queue::<commands::SeriesSearch>(client, *series_id).await
        }
        CommandCommand::EpisodeSearch { episode_ids } => {
            queue::<commands::EpisodeSearch>(client, episode_ids.clone()).await
        }
        CommandCommand::SeasonSearch { series_id, season } => {
            queue::<commands::SeasonSearch>(client, (*series_id, *season)).await
        }
        CommandCommand::MissingSearch => queue::<commands::MissingSearch>(client, ()).await,
        CommandCommand::CutoffSearch => queue::<commands::CutoffSearch>(client, ()).await,
        CommandCommand::Refresh { series_id } => {
            queue::<commands::Refresh>(client, *series_id).await
        }
        CommandCommand::Rescan { series_id } => queue::<commands::Rescan>(client, *series_id).await,
        CommandCommand::RssSync => queue::<commands::RssSync>(client, ()).await,
        CommandCommand::Rename { series_id } => queue::<commands::Rename>(client, *series_id).await,
    }
}

fn render(
    commands: &[CommandResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&CommandView { commands }, output, None, out)
}

/// Narrows `commands` by the optional `status` / `trigger` / `name` filters
/// (AND semantics). All-`None` returns the input unchanged, which is the
/// `commands list` no-flags contract. `name` matches case-insensitively as a substring of the
/// Name column (`command_name`).
fn apply_filters(
    commands: Vec<CommandResource>,
    status: Option<&CommandStatus>,
    trigger: Option<&CommandTrigger>,
    name: Option<&str>,
) -> Vec<CommandResource> {
    let name_lower = name.map(str::to_lowercase);
    commands
        .into_iter()
        .filter(|c| match status {
            Some(s) => c.status.as_ref() == Some(s),
            None => true,
        })
        .filter(|c| match trigger {
            Some(t) => c.trigger.as_ref() == Some(t),
            None => true,
        })
        .filter(|c| match name_lower.as_deref() {
            Some(q) => flat(c.command_name.as_ref()).to_lowercase().contains(q),
            None => true,
        })
        .collect()
}

/// Renders the `commands get` detail card.
fn render_command_detail(c: &CommandResource, color: bool) -> String {
    let raw_name = {
        let name = flat(c.name.as_ref());
        if name.is_empty() {
            flat(c.command_name.as_ref())
        } else {
            name
        }
    };
    let title = if raw_name.is_empty() {
        c.id.map_or_default(|n| format!("command {n}"))
    } else {
        format::humanize_enum(&raw_name)
    };
    let mut view = DetailView::new(title);

    if let Some(status) = c.status.as_ref() {
        view.badge(format::humanize_enum(&status.to_string()));
    }
    if let Some(trigger) = c.trigger.as_ref() {
        view.badge(format::humanize_enum(&trigger.to_string()));
    }

    let mut fields: Vec<(String, String)> = Vec::new();
    push_field(&mut fields, "ID", opt(c.id.as_ref()));
    if let Some(priority) = c.priority.as_ref() {
        push_field(
            &mut fields,
            "Priority",
            format::humanize_enum(&priority.to_string()),
        );
    }
    if let Some(result) = c.result.as_ref() {
        push_field(
            &mut fields,
            "Result",
            format::humanize_enum(&result.to_string()),
        );
    }
    push_field(&mut fields, "Message", flat(c.message.as_ref()));
    push_field(&mut fields, "Exception", flat(c.exception.as_ref()));
    if !fields.is_empty() {
        view.fields(None, fields);
    }

    let mut timing: Vec<(String, String)> = Vec::new();
    push_field(
        &mut timing,
        "Queued",
        format::datetime_opt(c.queued.as_ref()),
    );
    push_field(
        &mut timing,
        "Started",
        format::datetime_opt(c.started.as_ref()),
    );
    push_field(&mut timing, "Ended", format::datetime_opt(c.ended.as_ref()));
    push_field(&mut timing, "Duration", flat(c.duration.as_ref()));
    push_field(
        &mut timing,
        "Last Execution",
        format::datetime_opt(c.last_execution_time.as_ref()),
    );
    if !timing.is_empty() {
        view.fields(Some("Timing"), timing);
    }

    view.render(color)
}

/// Renders a single command as a JSON object, a CSV row or a table detail card.
fn render_get(
    command: &CommandResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(
        &output::Detail {
            list: output::Object {
                value: command,
                view: CommandView {
                    commands: slice::from_ref(command),
                },
            },
            card: |color| render_command_detail(command, color),
        },
        output,
        None,
        out,
    )
}

struct CommandView<'a> {
    commands: &'a [CommandResource],
}
impl output::Render for CommandView<'_> {
    type Data = [CommandResource];
    fn data(&self) -> &Self::Data {
        self.commands
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["ID", "Name", "Status", "Queued", "Ended"];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let commands = self.commands;
        commands
            .iter()
            .map(|c| {
                let (queued, ended) = if mode.is_table() {
                    (
                        format::datetime_opt(c.queued.as_ref()),
                        format::datetime_opt(c.ended.as_ref()),
                    )
                } else {
                    (
                        format::rfc3339_opt(c.queued.as_ref()),
                        format::rfc3339_opt(c.ended.as_ref()),
                    )
                };
                vec![
                    opt(c.id.as_ref()),
                    flat(c.command_name.as_ref()),
                    c.status
                        .as_ref()
                        .map_or_default(|s| format::humanize_enum(&s.to_string())),
                    queued,
                    ended,
                ]
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No commands.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonarr_core::models::{CommandPriority, CommandResult, CommandStatus, CommandTrigger};

    fn rows(commands: &[CommandResource], mode: OutputFormat) -> Vec<Vec<String>> {
        output::Render::rows(&CommandView { commands }, mode)
    }

    fn item() -> CommandResource {
        CommandResource {
            id: Some(crate::utils::test_ids::id(1)),
            queued: Some("2026-01-14T04:29:53Z".parse::<jiff::Timestamp>().unwrap()),
            ended: Some("2026-01-14T04:30:00Z".parse::<jiff::Timestamp>().unwrap()),
            ..Default::default()
        }
    }

    #[test]
    fn raw_datetimes_for_csv() {
        let built = rows(&[item()], OutputFormat::Csv);
        assert_eq!(built[0][3], "2026-01-14T04:29:53Z");
        assert_eq!(built[0][4], "2026-01-14T04:30:00Z");
    }

    #[test]
    fn humanized_datetimes_for_table() {
        let built = rows(&[item()], OutputFormat::Table);
        assert_eq!(built[0][3].len(), 16);
        assert_eq!(built[0][4].len(), 16);
    }

    fn full_command() -> CommandResource {
        CommandResource {
            id: Some(crate::utils::test_ids::id(1234)),
            name: Some("RefreshSeries".to_string()),
            status: Some(CommandStatus::Completed),
            trigger: Some(CommandTrigger::Manual),
            priority: Some(CommandPriority::Normal),
            result: Some(CommandResult::Successful),
            message: Some("Refreshing series".to_string()),
            queued: Some("2026-01-14T04:29:53Z".parse::<jiff::Timestamp>().unwrap()),
            started: Some("2026-01-14T04:29:53Z".parse::<jiff::Timestamp>().unwrap()),
            ended: Some("2026-01-14T04:30:00Z".parse::<jiff::Timestamp>().unwrap()),
            duration: Some("00:00:07".to_string()),
            ..Default::default()
        }
    }

    #[test]
    fn detail_full_command_shows_title_badges_and_groups() {
        let out = render_command_detail(&full_command(), false);
        assert!(out.starts_with("Refresh Series"), "humanized title: {out}");
        assert!(out.contains("Completed"), "status badge: {out}");
        assert!(out.contains("Manual"), "trigger badge: {out}");
        assert!(out.contains("ID"));
        assert!(out.contains("1234"));
        assert!(out.contains("Result"));
        assert!(out.contains("Successful"));
        assert!(out.contains("Message"));
        assert!(out.contains("Refreshing series"));
        assert!(out.contains("Timing"), "timing group heading: {out}");
        assert!(out.contains("Duration"));
        assert!(out.contains("00:00:07"));
    }

    #[test]
    fn detail_sparse_command_omits_timing_group() {
        let c = CommandResource {
            id: Some(crate::utils::test_ids::id(9)),
            name: Some("Backup".to_string()),
            ..Default::default()
        };
        let out = render_command_detail(&c, false);
        assert!(out.starts_with("Backup"));
        assert!(
            !out.contains("Timing"),
            "no timing heading when all timing empty: {out}"
        );
        assert!(!out.contains("Duration"));
    }

    #[test]
    fn detail_color_toggles_ansi() {
        let c = full_command();
        assert!(render_command_detail(&c, true).contains('\u{1b}'));
        assert!(!render_command_detail(&c, false).contains('\u{1b}'));
    }

    fn cmd(command_name: &str, status: CommandStatus, trigger: CommandTrigger) -> CommandResource {
        CommandResource {
            command_name: Some(command_name.to_string()),
            status: Some(status),
            trigger: Some(trigger),
            ..Default::default()
        }
    }

    #[test]
    fn no_filters_is_passthrough() {
        let v = vec![
            cmd("A", CommandStatus::Started, CommandTrigger::Manual),
            cmd("B", CommandStatus::Completed, CommandTrigger::Scheduled),
        ];
        let out = apply_filters(v, None, None, None);
        assert_eq!(out.len(), 2);
        assert_eq!(flat(out[0].command_name.as_ref()), "A");
        assert_eq!(flat(out[1].command_name.as_ref()), "B");
    }

    #[test]
    fn filter_by_status() {
        let v = vec![
            cmd("A", CommandStatus::Started, CommandTrigger::Manual),
            cmd("B", CommandStatus::Completed, CommandTrigger::Manual),
        ];
        let out = apply_filters(v, Some(&CommandStatus::Started), None, None);
        assert_eq!(out.len(), 1);
        assert_eq!(flat(out[0].command_name.as_ref()), "A");
    }

    #[test]
    fn filter_by_trigger_drops_scheduled() {
        let v = vec![
            cmd("A", CommandStatus::Completed, CommandTrigger::Manual),
            cmd(
                "Process Monitored Downloads",
                CommandStatus::Completed,
                CommandTrigger::Scheduled,
            ),
        ];
        let out = apply_filters(v, None, Some(&CommandTrigger::Manual), None);
        assert_eq!(out.len(), 1);
        assert_eq!(flat(out[0].command_name.as_ref()), "A");
    }

    #[test]
    fn filter_by_name_is_case_insensitive() {
        let v = vec![
            cmd(
                "Process Monitored Downloads",
                CommandStatus::Completed,
                CommandTrigger::Scheduled,
            ),
            cmd(
                "Refresh Series",
                CommandStatus::Completed,
                CommandTrigger::Manual,
            ),
        ];
        let out = apply_filters(v, None, None, Some("PROCESS"));
        assert_eq!(out.len(), 1);
        assert_eq!(
            flat(out[0].command_name.as_ref()),
            "Process Monitored Downloads"
        );
    }

    #[test]
    fn filters_combine_with_and() {
        let v = vec![
            cmd(
                "Refresh Series",
                CommandStatus::Started,
                CommandTrigger::Manual,
            ),
            cmd(
                "Refresh Series",
                CommandStatus::Completed,
                CommandTrigger::Manual,
            ),
            cmd("RSS Sync", CommandStatus::Started, CommandTrigger::Manual),
        ];
        // status=Started AND name~refresh -> only the first row satisfies both.
        let out = apply_filters(v, Some(&CommandStatus::Started), None, Some("refresh"));
        assert_eq!(out.len(), 1);
        assert_eq!(flat(out[0].command_name.as_ref()), "Refresh Series");
        assert_eq!(out[0].status, Some(CommandStatus::Started));
    }

    #[test]
    fn status_none_row_excluded_by_status_filter() {
        let v = vec![CommandResource {
            command_name: Some("X".to_string()),
            status: None,
            ..Default::default()
        }];
        let out = apply_filters(v, Some(&CommandStatus::Started), None, None);
        assert_eq!(out, [] as [CommandResource; 0]);
    }

    #[test]
    fn list_parses_filter_flags() {
        let cli = crate::cli::Cli::try_parse_from([
            "sonarr",
            "commands",
            "list",
            "--status",
            "started",
            "--trigger",
            "manual",
            "--name",
            "process",
        ])
        .expect("parse commands list with filters");
        let crate::cli::Command::Commands {
            command:
                CommandCommand::List {
                    status,
                    trigger,
                    name,
                },
        } = cli.command
        else {
            panic!("expected command list");
        };
        assert_eq!(status, Some(CommandStatus::Started));
        assert_eq!(trigger, Some(CommandTrigger::Manual));
        assert_eq!(name.as_deref(), Some("process"));
    }

    #[test]
    fn list_parses_with_no_filters() {
        let cli = crate::cli::Cli::try_parse_from(["sonarr", "commands", "list"])
            .expect("parse bare commands list");
        let crate::cli::Command::Commands {
            command:
                CommandCommand::List {
                    status,
                    trigger,
                    name,
                },
        } = cli.command
        else {
            panic!("expected command list");
        };
        assert!(status.is_none() && trigger.is_none() && name.is_none());
    }
}

#[cfg(test)]
mod id_validation_tests {
    #[test]
    fn episode_list_rejects_zero_series_id() {
        assert!(
            crate::cli::Cli::try_parse_from(["sonarr", "episodes", "list", "--series-id", "0"])
                .is_err()
        );
    }

    #[test]
    fn episode_search_needs_an_id() {
        let argv = ["sonarr", "commands", "episode-search"];
        let kind = |rest: &[&str]| {
            crate::cli::Cli::try_parse_from(argv.iter().chain(rest))
                .err()
                .map(|error| error.kind())
        };
        assert_eq!(kind(&["--episode-ids", "1,2"]), None);
        assert_eq!(
            kind(&[]),
            Some(clap::error::ErrorKind::MissingRequiredArgument)
        );
    }

    #[test]
    fn episode_search_rejects_zero_in_list() {
        assert!(
            crate::cli::Cli::try_parse_from([
                "sonarr",
                "commands",
                "episode-search",
                "--episode-ids",
                "1,0",
            ])
            .is_err()
        );
    }

    #[test]
    fn run_parses_name_and_object_body() {
        let cli = crate::cli::Cli::try_parse_from([
            "sonarr",
            "commands",
            "run",
            "DownloadedEpisodesScan",
            "--body",
            r#"{"path":"/x","importMode":"copy"}"#,
        ])
        .expect("parse commands run with a body");
        let crate::cli::Command::Commands {
            command: super::CommandCommand::Run { name, body },
        } = cli.command
        else {
            panic!("expected commands run");
        };
        assert_eq!(name, "DownloadedEpisodesScan");
        let body = body.expect("body");
        assert_eq!(body.get("path"), Some(&serde_json::json!("/x")));
        assert_eq!(body.get("importMode"), Some(&serde_json::json!("copy")));
    }

    #[test]
    fn run_parses_without_a_body() {
        let cli = crate::cli::Cli::try_parse_from(["sonarr", "commands", "run", "Backup"])
            .expect("parse bare commands run");
        let crate::cli::Command::Commands {
            command: super::CommandCommand::Run { name, body },
        } = cli.command
        else {
            panic!("expected commands run");
        };
        assert_eq!(name, "Backup");
        assert!(body.is_none());
    }

    #[test]
    fn run_rejects_non_object_and_malformed_bodies() {
        for body in ["[1]", "\"x\"", "3", "null", "{\"path\":"] {
            assert!(
                crate::cli::Cli::try_parse_from([
                    "sonarr", "commands", "run", "Backup", "--body", body
                ])
                .is_err(),
                "{body}"
            );
        }
    }

    #[test]
    fn season_search_accepts_season_zero() {
        // Season 0 (Specials) is a valid season *number*, not an entity id.
        crate::cli::Cli::try_parse_from([
            "sonarr",
            "commands",
            "season-search",
            "--series-id",
            "1",
            "--season",
            "0",
        ])
        .expect("season 0 must remain valid");
    }
}
