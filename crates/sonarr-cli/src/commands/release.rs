//! `sonarr releases`: interactive indexer search and grab, and title parsing.

use clap::{Args, Subcommand};
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::releases;
use sonarr_core::SonarrClient;
use sonarr_core::models::ReleaseResource;
#[cfg(feature = "v5")]
use sonarr_core::models::v5;

use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flag, flat, format, opt};

/// `releases` subcommands.
#[derive(Subcommand)]
pub(crate) enum ReleaseCommand {
    /// Search indexers for releases of an episode or a season.
    Search(SearchArgs),
    /// Search indexers like `search`, with Sonarr's decision and rejection reasons per release (Sonarr v5).
    #[cfg(feature = "v5")]
    Decisions(SearchArgs),
    /// Grab a release (guid + indexer-id from a search row).
    Grab {
        /// Release guid.
        #[arg(long)]
        guid: String,
        /// Indexer id.
        #[arg(long)]
        indexer_id: sonarr_core::models::IndexerId,
    },
    /// Show how Sonarr parses a release title: matched series and episodes,
    /// quality, languages and custom-format score (read-only; grabs nothing).
    Parse {
        /// Release title to parse.
        #[arg(value_parser = crate::commands::parse::non_blank_title)]
        title: String,
        /// File path to parse instead of the title (Sonarr still requires the title).
        #[arg(long)]
        path: Option<String>,
    },
}

/// What to search for: `--episode-id` alone, or `--series-id` with `--season`.
#[derive(Args)]
pub(crate) struct SearchArgs {
    /// Series id; needs --season.
    #[arg(long, requires = "season", required_unless_present = "episode_id")]
    series_id: Option<sonarr_core::models::SeriesId>,
    /// Episode id, instead of --series-id and --season.
    #[arg(long, conflicts_with_all = ["series_id", "season"])]
    episode_id: Option<sonarr_core::models::EpisodeId>,
    /// Season number of the series (0 is the specials).
    #[arg(long, requires = "series_id")]
    season: Option<i32>,
}

impl SearchArgs {
    fn search(&self) -> sonarr_core::Result<releases::ReleaseSearch> {
        releases::ReleaseSearch::from_filters(self.series_id, self.episode_id, self.season)
    }
}

/// Runs a `releases` subcommand.
pub(crate) async fn run<'a>(
    command: &'a ReleaseCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'a>> {
    Ok(match command {
        ReleaseCommand::Search(args) => {
            let found = releases::Search::call(client, args.search()?).await?;
            Outcome::list(move |format, out| render(&found, format, out))
        }
        #[cfg(feature = "v5")]
        ReleaseCommand::Decisions(args) => {
            let found = releases::Decisions::call(client, args.search()?).await?;
            Outcome::list(move |format, out| render_decisions(&found, format, out))
        }
        ReleaseCommand::Grab { guid, indexer_id } => {
            releases::Grab::call(client, (guid.clone(), *indexer_id)).await?;
            Outcome::Receipt(Receipt::release_grab(guid, *indexer_id))
        }
        ReleaseCommand::Parse { title, path } => {
            return crate::commands::parse::run(title, path.as_deref(), client).await;
        }
    })
}

fn render(
    releases: &[ReleaseResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&ReleaseView { releases }, output, None, out)
}

struct ReleaseView<'a> {
    releases: &'a [ReleaseResource],
}
impl output::Render for ReleaseView<'_> {
    type Data = [ReleaseResource];
    fn data(&self) -> &Self::Data {
        self.releases
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = [
            "Title",
            "Indexer ID",
            "Protocol",
            "Size",
            "Age (h)",
            "Seeders",
            "Approved",
            "GUID",
        ];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let releases = self.releases;
        releases
            .iter()
            .map(|r| {
                vec![
                    flat(r.title.as_ref()),
                    opt(r.indexer_id.as_ref()),
                    r.protocol
                        .as_ref()
                        .map_or_default(|p| format::humanize_enum(&p.to_string())),
                    opt(r.size.as_ref()),
                    opt(r.age_hours.as_ref()),
                    opt(r.seeders.as_ref()),
                    flag(r.approved.as_ref(), mode.is_table()),
                    flat(r.guid.as_ref()),
                ]
            })
            .collect()
    }
}

#[cfg(feature = "v5")]
fn render_decisions(
    releases: &[v5::ReleaseResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&DecisionView { releases }, output, None, out)
}

/// The `Decision` cell: the first of `approved`, `temporarily rejected` and
/// `rejected` whose flag is true, or empty when none is.
#[cfg(feature = "v5")]
fn decision_label(decision: Option<&v5::ReleaseDecisionResource>) -> &'static str {
    let Some(decision) = decision else {
        return "";
    };
    if decision.approved == Some(true) {
        "approved"
    } else if decision.temporarily_rejected == Some(true) {
        "temporarily rejected"
    } else if decision.rejected == Some(true) {
        "rejected"
    } else {
        ""
    }
}

/// The `Rejections` cell: each rejection's message, or its reason's wire
/// string when the message is absent or empty, joined with `"; "` in order.
#[cfg(feature = "v5")]
fn rejections_cell(decision: Option<&v5::ReleaseDecisionResource>) -> String {
    let Some(rejections) = decision.and_then(|d| d.rejections.as_ref()) else {
        return String::new();
    };
    rejections
        .iter()
        .map(|rejection| match rejection.message.as_deref() {
            Some(message) if !message.is_empty() => message.to_owned(),
            _ => rejection
                .reason
                .as_ref()
                .map_or_default(|reason| reason.as_str().to_owned()),
        })
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(feature = "v5")]
struct DecisionView<'a> {
    releases: &'a [v5::ReleaseResource],
}
#[cfg(feature = "v5")]
impl output::Render for DecisionView<'_> {
    type Data = [v5::ReleaseResource];
    fn data(&self) -> &Self::Data {
        self.releases
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = [
            "Title",
            "Indexer ID",
            "Protocol",
            "Size",
            "Age (h)",
            "Seeders",
            "Approved",
            "GUID",
            "Decision",
            "Rejections",
        ];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        self.releases
            .iter()
            .map(|r| {
                let decision = r.decision.as_ref();
                let approved = decision.and_then(|d| d.approved);
                let mut row = match r.release.as_ref() {
                    Some(release) => vec![
                        flat(release.title.as_ref()),
                        opt(release.indexer_id.as_ref()),
                        release
                            .protocol
                            .as_ref()
                            .map_or_default(|p| format::humanize_enum(&p.to_string())),
                        opt(release.size.as_ref()),
                        opt(release.age_hours.as_ref()),
                        opt(release.seeders.as_ref()),
                        flag(approved.as_ref(), mode.is_table()),
                        flat(release.guid.as_ref()),
                    ],
                    None => vec![String::new(); 8],
                };
                row.push(decision_label(decision).to_owned());
                row.push(rejections_cell(decision));
                row
            })
            .collect()
    }
}

#[cfg(all(test, feature = "v5"))]
mod decision_tests {
    use sonarr_core::models::v5::{
        DownloadRejectionReason, DownloadRejectionResource, ReleaseDecisionResource,
    };

    use super::{decision_label, rejections_cell};

    /// A decision from its `[approved, temporarily_rejected, rejected]` flags.
    fn decision(flags: [bool; 3]) -> ReleaseDecisionResource {
        let [approved, temporarily_rejected, rejected] = flags;
        ReleaseDecisionResource {
            approved: Some(approved),
            temporarily_rejected: Some(temporarily_rejected),
            rejected: Some(rejected),
            ..Default::default()
        }
    }

    fn rejection(
        message: Option<&str>,
        reason: DownloadRejectionReason,
    ) -> DownloadRejectionResource {
        DownloadRejectionResource {
            message: message.map(str::to_owned),
            reason: Some(reason),
            ..Default::default()
        }
    }

    #[test]
    fn decision_label_names_the_first_true_flag() {
        assert_eq!(
            decision_label(Some(&decision([true, false, false]))),
            "approved"
        );
        assert_eq!(
            decision_label(Some(&decision([false, true, false]))),
            "temporarily rejected"
        );
        assert_eq!(
            decision_label(Some(&decision([false, false, true]))),
            "rejected"
        );
        // Sonarr never sets both, but the label checks temporary first.
        assert_eq!(
            decision_label(Some(&decision([false, true, true]))),
            "temporarily rejected"
        );
        assert_eq!(decision_label(Some(&decision([false, false, false]))), "");
        assert_eq!(
            decision_label(Some(&ReleaseDecisionResource::default())),
            ""
        );
        assert_eq!(decision_label(None), "");
    }

    #[test]
    fn rejections_cell_joins_messages_and_falls_back_to_the_reason() {
        let decision = ReleaseDecisionResource {
            rejections: Some(vec![
                rejection(
                    Some("CAM is not wanted"),
                    DownloadRejectionReason::QualityNotWanted,
                ),
                rejection(None, DownloadRejectionReason::MinimumAgeDelay),
                rejection(None, DownloadRejectionReason::Blocklisted),
                rejection(
                    Some(""),
                    DownloadRejectionReason::Other("someFutureReason".into()),
                ),
            ]),
            ..Default::default()
        };
        assert_eq!(
            rejections_cell(Some(&decision)),
            "CAM is not wanted; minimumAgeDelay; blocklisted; someFutureReason"
        );
    }

    #[test]
    fn rejections_cell_is_empty_without_rejections() {
        assert_eq!(rejections_cell(None), "");
        assert_eq!(
            rejections_cell(Some(&ReleaseDecisionResource::default())),
            ""
        );
        let none = ReleaseDecisionResource {
            rejections: None,
            ..Default::default()
        };
        assert_eq!(rejections_cell(Some(&none)), "");
        let empty = ReleaseDecisionResource {
            rejections: Some(vec![]),
            ..Default::default()
        };
        assert_eq!(rejections_cell(Some(&empty)), "");
    }

    #[test]
    fn decisions_rejects_zero_episode_id() {
        let argv = ["sonarr", "releases", "decisions", "--episode-id"];
        let parse = |id| crate::cli::Cli::try_parse_from(argv.into_iter().chain([id]));
        assert_eq!(parse("1").err().map(|error| error.to_string()), None);
        assert!(parse("0").is_err());
    }
}

#[cfg(test)]
mod id_validation_tests {
    #[test]
    fn indexer_get_rejects_zero_id() {
        assert!(
            crate::cli::Cli::try_parse_from(["sonarr", "indexers", "get", "--id", "0"]).is_err()
        );
    }

    #[test]
    fn release_search_takes_an_episode_or_a_series_and_season() {
        let parse = |flags: &str| {
            let argv = ["sonarr", "releases", "search"];
            crate::cli::Cli::try_parse_from(argv.into_iter().chain(flags.split_whitespace()))
        };
        // Season 0 (Specials) is excluded from the positive-id rule.
        for flags in ["--episode-id 9", "--series-id 1 --season 0"] {
            assert_eq!(
                parse(flags).err().map(|error| error.to_string()),
                None,
                "{flags}"
            );
        }
        for flags in [
            "",
            "--series-id 1",
            "--season 1",
            "--series-id 1 --episode-id 9",
            "--episode-id 9 --season 1",
            "--series-id 1 --episode-id 9 --season 1",
            "--series-id 0 --season 1",
            "--episode-id 0",
        ] {
            assert!(parse(flags).is_err(), "{flags}");
        }
    }

    #[test]
    fn delay_profile_reorder_rejects_zero_after() {
        assert!(
            crate::cli::Cli::try_parse_from([
                "sonarr",
                "delay-profiles",
                "reorder",
                "1",
                "--after",
                "0",
            ])
            .is_err()
        );
    }
}
