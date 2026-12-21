//! `sonarr history`: grab/import/failure history.

use clap::{Args, Subcommand};
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::{Page, history};
use sonarr_core::SonarrClient;
use sonarr_core::client::HistoryQuery;
use sonarr_core::models::{EpisodeHistoryEventType, HistoryResource};

use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flat, format, opt};
use crate::utils::paging::{PageArgs, PageMeta};

/// `history` subcommands.
#[derive(Subcommand)]
pub(crate) enum HistoryCommand {
    /// List history records (paged).
    List(HistoryListArgs),
    /// Show full history for one series.
    Series {
        /// Series id.
        series_id: sonarr_core::models::SeriesId,
        /// Restrict to one season number.
        #[arg(long)]
        season: Option<i32>,
        /// Restrict to one history event type.
        #[arg(long, value_enum)]
        event_type: Option<EpisodeHistoryEventType>,
        /// Embed each record's series.
        #[arg(long)]
        include_series: bool,
        /// Embed each record's episode.
        #[arg(long)]
        include_episode: bool,
    },
    /// Show full history for one season of a series (Sonarr v5).
    #[cfg(feature = "v5")]
    Season {
        /// Series id.
        series_id: sonarr_core::models::SeriesId,
        /// Season number (0 is specials).
        season_number: i32,
        /// Restrict to one history event type.
        #[arg(long, value_enum)]
        event_type: Option<EpisodeHistoryEventType>,
        /// Embed each record's series.
        #[arg(long)]
        include_series: bool,
        /// Embed each record's episode.
        #[arg(long)]
        include_episode: bool,
    },
    /// Show full history for one episode (Sonarr v5).
    #[cfg(feature = "v5")]
    Episode {
        /// Episode id.
        episode_id: sonarr_core::models::EpisodeId,
        /// Restrict to one history event type.
        #[arg(long, value_enum)]
        event_type: Option<EpisodeHistoryEventType>,
        /// Embed each record's series.
        #[arg(long)]
        include_series: bool,
        /// Embed each record's episode.
        #[arg(long)]
        include_episode: bool,
    },
    /// Mark a grab as failed (triggers a re-search).
    Retry {
        /// History record id.
        id: sonarr_core::models::HistoryId,
    },
}

/// Arguments of `history list`.
#[derive(Args)]
pub(crate) struct HistoryListArgs {
    #[command(flatten)]
    paging: PageArgs,
    /// Filter to a series id (repeatable).
    #[arg(long,
        action = clap::ArgAction::Append)]
    series_id: Vec<sonarr_core::models::SeriesId>,
    /// Filter to one episode id.
    #[arg(long)]
    episode_id: Option<sonarr_core::models::EpisodeId>,
    /// Filter to a history event type (repeatable).
    #[arg(long, value_enum, action = clap::ArgAction::Append)]
    event_type: Vec<EpisodeHistoryEventType>,
    /// Filter to one download-client download id.
    #[arg(long)]
    download_id: Option<String>,
    /// Filter to a language id (repeatable).
    #[arg(long, action = clap::ArgAction::Append)]
    language: Vec<i32>,
    /// Filter to a quality id (repeatable).
    #[arg(long, action = clap::ArgAction::Append)]
    quality: Vec<i32>,
    /// Embed each record's series (`false` to leave it out).
    #[arg(long, action = clap::ArgAction::Set, default_value_t = true)]
    include_series: bool,
    /// Embed each record's episode (`false` to leave it out).
    #[arg(long, action = clap::ArgAction::Set, default_value_t = true)]
    include_episode: bool,
}

impl HistoryListArgs {
    fn query(&self) -> HistoryQuery {
        HistoryQuery {
            series_ids: self.series_id.clone(),
            episode_id: self.episode_id,
            include_series: Some(self.include_series),
            include_episode: Some(self.include_episode),
            event_types: self.event_type.clone(),
            download_id: self.download_id.clone(),
            languages: self.language.clone(),
            quality: self.quality.clone(),
        }
    }
}

/// Lists one page of history records.
async fn run_list(
    args: &HistoryListArgs,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    let result = history::List::call(
        client,
        Page {
            paging: args.paging.to_request(),
            query: args.query(),
        },
    )
    .await?;
    let records = result.records.as_ref().map_or(0, Vec::len);
    let meta = PageMeta::new(
        args.paging.page,
        args.paging.page_size,
        result.total_records,
        records,
    );
    Ok(Outcome::paged(meta, move |format, page, out| {
        render(&result, format, out, page)
    }))
}

/// The event-type filter and embedding switches; an unset switch is left out.
fn filter(
    event_type: Option<&EpisodeHistoryEventType>,
    include_series: bool,
    include_episode: bool,
) -> history::HistoryFilter {
    history::HistoryFilter {
        event_type: event_type.cloned(),
        include_series: include_series.then_some(true),
        include_episode: include_episode.then_some(true),
    }
}

/// Renders unpaged history records.
fn records(records: Vec<HistoryResource>) -> Outcome<'static> {
    Outcome::list(move |format, out| {
        output::emit(&HistoryView { items: &records }, format, None, out)
    })
}

/// Runs a `history` subcommand.
pub(crate) async fn run(
    command: &HistoryCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match command {
        HistoryCommand::List(args) => return run_list(args, client).await,
        HistoryCommand::Series {
            series_id,
            season,
            event_type,
            include_series,
            include_episode,
        } => records(
            history::Series::call(
                client,
                history::SeriesHistory {
                    series_id: *series_id,
                    season_number: *season,
                    filter: filter(event_type.as_ref(), *include_series, *include_episode),
                },
            )
            .await?,
        ),
        #[cfg(feature = "v5")]
        HistoryCommand::Season {
            series_id,
            season_number,
            event_type,
            include_series,
            include_episode,
        } => records(
            history::Season::call(
                client,
                history::SeasonHistory {
                    series_id: *series_id,
                    season_number: *season_number,
                    filter: filter(event_type.as_ref(), *include_series, *include_episode),
                },
            )
            .await?,
        ),
        #[cfg(feature = "v5")]
        HistoryCommand::Episode {
            episode_id,
            event_type,
            include_series,
            include_episode,
        } => records(
            history::Episode::call(
                client,
                (
                    *episode_id,
                    filter(event_type.as_ref(), *include_series, *include_episode),
                ),
            )
            .await?,
        ),
        HistoryCommand::Retry { id } => {
            history::Retry::call(client, *id).await?;
            Outcome::Receipt(Receipt::with_ids("retry", "History", &[*id]))
        }
    })
}

fn render(
    paging: &sonarr_core::models::HistoryResourcePagingResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
    page: Option<PageMeta>,
) -> crate::error::Result<()> {
    let items = paging.records.as_ref().map_or(&[][..], Vec::as_slice);
    output::emit(
        &output::Paged::new(
            &HistoryView { items },
            paging.page,
            paging.page_size,
            paging.total_records,
        ),
        output,
        page,
        out,
    )
}

struct HistoryView<'a> {
    items: &'a [HistoryResource],
}
impl output::Render for HistoryView<'_> {
    type Data = [HistoryResource];
    fn data(&self) -> &Self::Data {
        self.items
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = [
            "ID",
            "Event",
            "Series ID",
            "Episode ID",
            "Source Title",
            "Date",
        ];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let items = self.items;
        items
            .iter()
            .map(|h| {
                let date = if mode.is_table() {
                    format::datetime_opt(h.date.as_ref())
                } else {
                    format::rfc3339_opt(h.date.as_ref())
                };
                vec![
                    opt(h.id.as_ref()),
                    h.event_type
                        .as_ref()
                        .map_or_default(|e| format::humanize_enum(&e.to_string())),
                    opt(h.series_id.as_ref()),
                    opt(h.episode_id.as_ref()),
                    flat(h.source_title.as_ref()),
                    date,
                ]
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No history records.")
    }
}

#[cfg(test)]
mod tests {
    use super::{EpisodeHistoryEventType, HistoryCommand};
    use sonarr_core::models::HistoryResource;

    fn rows(items: &[HistoryResource], mode: crate::output::OutputFormat) -> Vec<Vec<String>> {
        crate::output::Render::rows(&super::HistoryView { items }, mode)
    }

    #[test]
    fn history_list_include_series_false_parses() {
        let cli = crate::cli::Cli::try_parse_from([
            "sonarr",
            "history",
            "list",
            "--include-series",
            "false",
        ])
        .expect("parse history list");
        let crate::cli::Command::History {
            command:
                HistoryCommand::List(super::HistoryListArgs {
                    include_series,
                    include_episode,
                    ..
                }),
        } = cli.command
        else {
            panic!("expected `history list`");
        };
        assert!(!include_series);
        assert!(include_episode, "--include-episode defaults to true");
    }

    #[test]
    fn history_list_repeats_series_id_and_event_type() {
        let cli = crate::cli::Cli::try_parse_from([
            "sonarr",
            "history",
            "list",
            "--series-id",
            "1",
            "--series-id",
            "2",
            "--event-type",
            "grabbed",
            "--event-type",
            "download-failed",
            "--download-id",
            "abc",
        ])
        .expect("parse history list");
        let crate::cli::Command::History {
            command:
                HistoryCommand::List(super::HistoryListArgs {
                    series_id,
                    event_type,
                    download_id,
                    ..
                }),
        } = cli.command
        else {
            panic!("expected `history list`");
        };
        assert_eq!(series_id, crate::utils::test_ids::ids([1, 2]));
        assert_eq!(
            event_type,
            [
                EpisodeHistoryEventType::Grabbed,
                EpisodeHistoryEventType::DownloadFailed
            ]
        );
        assert_eq!(download_id.as_deref(), Some("abc"));
    }

    fn item() -> HistoryResource {
        HistoryResource {
            id: Some(crate::utils::test_ids::id(1)),
            date: Some("2026-01-14T04:29:53Z".parse::<jiff::Timestamp>().unwrap()),
            ..Default::default()
        }
    }

    #[test]
    fn raw_date_for_csv() {
        assert_eq!(
            rows(&[item()], crate::output::OutputFormat::Csv)[0][5],
            "2026-01-14T04:29:53Z"
        );
    }

    #[test]
    fn humanized_date_for_table() {
        assert_eq!(
            rows(&[item()], crate::output::OutputFormat::Table)[0][5].len(),
            16
        );
    }
}

#[cfg(test)]
mod parse_tests {
    use super::HistoryCommand;
    use sonarr_core::models::EpisodeHistoryEventType;

    fn history_command(args: &[&str]) -> HistoryCommand {
        let cli = crate::cli::Cli::try_parse_from(args).expect("history command parses");
        let crate::cli::Command::History { command } = cli.command else {
            panic!("expected a history command");
        };
        command
    }

    #[test]
    fn list_accepts_episode_id() {
        let command = history_command(&["sonarr", "history", "list", "--episode-id", "5"]);
        assert!(matches!(
            command,
            HistoryCommand::List(super::HistoryListArgs {
                episode_id,
                ..
            }) if episode_id.is_some_and(|id| id.get() == 5)
        ));
    }

    #[test]
    fn list_rejects_zero_episode_id() {
        assert!(
            crate::cli::Cli::try_parse_from(["sonarr", "history", "list", "--episode-id", "0"])
                .is_err()
        );
    }

    #[test]
    fn series_accepts_season_and_event_type() {
        let command = history_command(&[
            "sonarr",
            "history",
            "series",
            "3",
            "--season",
            "1",
            "--event-type",
            "grabbed",
        ]);
        assert!(matches!(
            command,
            HistoryCommand::Series {
                series_id,
                season: Some(1),
                event_type: Some(EpisodeHistoryEventType::Grabbed),
                include_series: false,
                include_episode: false,
            } if series_id.get() == 3
        ));
    }

    #[test]
    fn series_event_types_are_kebab_case_and_map_to_core() {
        for (value, expected) in [
            ("unknown", EpisodeHistoryEventType::Unknown),
            ("grabbed", EpisodeHistoryEventType::Grabbed),
            (
                "series-folder-imported",
                EpisodeHistoryEventType::SeriesFolderImported,
            ),
            (
                "download-folder-imported",
                EpisodeHistoryEventType::DownloadFolderImported,
            ),
            ("download-failed", EpisodeHistoryEventType::DownloadFailed),
            (
                "episode-file-deleted",
                EpisodeHistoryEventType::EpisodeFileDeleted,
            ),
            (
                "episode-file-renamed",
                EpisodeHistoryEventType::EpisodeFileRenamed,
            ),
            ("download-ignored", EpisodeHistoryEventType::DownloadIgnored),
        ] {
            let command =
                history_command(&["sonarr", "history", "series", "3", "--event-type", value]);
            let HistoryCommand::Series {
                event_type: Some(arg),
                ..
            } = command
            else {
                panic!("expected history series with an event type for {value}");
            };
            assert_eq!(arg, expected);
        }
    }

    #[test]
    fn series_rejects_zero_series_id() {
        assert!(crate::cli::Cli::try_parse_from(["sonarr", "history", "series", "0"]).is_err());
    }

    #[cfg(feature = "v5")]
    #[test]
    fn season_accepts_specials_and_every_option() {
        let command = history_command(&[
            "sonarr",
            "history",
            "season",
            "3",
            "0",
            "--event-type",
            "grabbed",
            "--include-series",
            "--include-episode",
        ]);
        assert!(matches!(
            command,
            HistoryCommand::Season {
                series_id,
                season_number: 0,
                event_type: Some(EpisodeHistoryEventType::Grabbed),
                include_series: true,
                include_episode: true,
            } if series_id.get() == 3
        ));
    }

    #[cfg(feature = "v5")]
    #[test]
    fn season_rejects_zero_series_id_and_needs_a_season() {
        assert!(
            crate::cli::Cli::try_parse_from(["sonarr", "history", "season", "0", "1"]).is_err()
        );
        assert!(crate::cli::Cli::try_parse_from(["sonarr", "history", "season", "3"]).is_err());
    }

    #[cfg(feature = "v5")]
    #[test]
    fn episode_defaults_to_no_filters() {
        let command = history_command(&["sonarr", "history", "episode", "5"]);
        assert!(matches!(
            command,
            HistoryCommand::Episode {
                episode_id,
                event_type: None,
                include_series: false,
                include_episode: false,
            } if episode_id.get() == 5
        ));
    }

    #[cfg(feature = "v5")]
    #[test]
    fn episode_rejects_zero_episode_id() {
        assert!(crate::cli::Cli::try_parse_from(["sonarr", "history", "episode", "0"]).is_err());
    }
}
