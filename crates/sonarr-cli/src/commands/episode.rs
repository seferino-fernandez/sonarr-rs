//! `sonarr episodes`: inspect episodes.

use std::slice;

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::episodes;
use sonarr_core::SonarrClient;
use sonarr_core::client::EpisodeQuery;
use sonarr_core::models::EpisodeResource;

use crate::output::{self, Outcome, OutputFormat, flag, flat, opt};
use crate::utils::filters::switch;

/// `episodes` subcommands.
#[derive(Subcommand)]
pub(crate) enum EpisodeCommand {
    /// List episodes by series, episode ids or episode file.
    ///
    /// Sonarr needs `--series-id`, `--episode-id` or `--episode-file-id`;
    /// without one it returns an error.
    List {
        /// Series id.
        #[arg(long)]
        series_id: Option<sonarr_core::models::SeriesId>,
        /// Restrict a series' episodes to one season number.
        #[arg(long)]
        season: Option<i32>,
        /// Episode id to fetch (repeatable).
        #[arg(long,
            action = clap::ArgAction::Append)]
        episode_id: Vec<sonarr_core::models::EpisodeId>,
        /// Fetch the episodes of this episode file id.
        #[arg(long)]
        episode_file_id: Option<sonarr_core::models::EpisodeFileId>,
        /// Embed each episode's series.
        #[arg(long)]
        include_series: bool,
        /// Embed each episode's file.
        #[arg(long)]
        include_episode_file: bool,
        /// Include episode images.
        #[arg(long)]
        include_images: bool,
    },
    /// Show a single episode by id.
    Get {
        /// Episode id.
        id: sonarr_core::models::EpisodeId,
    },
    /// Set whether episodes are monitored.
    Monitor {
        /// Episode ids (comma-separated).
        #[arg(long, required = true, value_delimiter = ',')]
        episode_ids: Vec<sonarr_core::models::EpisodeId>,
        /// `true` to monitor, `false` to unmonitor.
        #[arg(action = clap::ArgAction::Set)]
        monitored: bool,
    },
}

/// Runs an `episodes` subcommand.
pub(crate) async fn run(
    command: &EpisodeCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match command {
        EpisodeCommand::List {
            series_id,
            season,
            episode_id,
            episode_file_id,
            include_series,
            include_episode_file,
            include_images,
        } => {
            let query = EpisodeQuery {
                series_id: *series_id,
                season_number: *season,
                episode_ids: episode_id.clone(),
                episode_file_id: *episode_file_id,
                include_series: switch(*include_series),
                include_episode_file: switch(*include_episode_file),
                include_images: switch(*include_images),
            };
            let found = episodes::List::call(client, query).await?;
            Outcome::list(move |format, out| render(&found, format, out))
        }
        EpisodeCommand::Get { id } => {
            let found = episodes::Get::call(client, *id).await?;
            Outcome::detail(move |format, out| {
                output::emit(&episode_object(&found), format, None, out)
            })
        }
        EpisodeCommand::Monitor {
            episode_ids,
            monitored,
        } => {
            let updated =
                episodes::SetMonitored::call(client, (episode_ids.clone(), *monitored)).await?;
            Outcome::list(move |format, out| render(&updated, format, out))
        }
    })
}

fn render(
    episodes: &[EpisodeResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&EpisodeView { episodes }, output, None, out)
}

fn episode_object(episode: &EpisodeResource) -> impl output::Render {
    output::Object {
        value: episode,
        view: EpisodeView {
            episodes: slice::from_ref(episode),
        },
    }
}

struct EpisodeView<'a> {
    episodes: &'a [EpisodeResource],
}
impl output::Render for EpisodeView<'_> {
    type Data = [EpisodeResource];
    fn data(&self) -> &Self::Data {
        self.episodes
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = [
            "ID",
            "Season",
            "Episode",
            "Title",
            "Aired",
            "HasFile",
            "Monitored",
        ];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let episodes = self.episodes;
        episodes
            .iter()
            .map(|e| {
                vec![
                    opt(e.id.as_ref()),
                    opt(e.season_number.as_ref()),
                    opt(e.episode_number.as_ref()),
                    flat(e.title.as_ref()),
                    flat(e.air_date.as_ref()),
                    flag(e.has_file.as_ref(), mode.is_table()),
                    flag(e.monitored.as_ref(), mode.is_table()),
                ]
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No episodes for this series.")
    }
}

#[cfg(test)]
mod tests {
    use super::EpisodeCommand;

    #[test]
    fn series_id_parses_and_no_alias_is_accepted() {
        assert!(
            crate::cli::Cli::try_parse_from(["sonarr", "episodes", "list", "--series", "5"])
                .is_err()
        );
        let cli =
            crate::cli::Cli::try_parse_from(["sonarr", "episodes", "list", "--series-id", "5"])
                .expect("parse episodes list");
        let crate::cli::Command::Episodes {
            command: EpisodeCommand::List { series_id, .. },
        } = cli.command
        else {
            panic!("expected `episodes list`");
        };
        assert_eq!(series_id, Some(crate::utils::test_ids::id(5)));
    }

    #[test]
    fn monitor_parses_comma_separated_ids_and_positional_bool() {
        let cli = crate::cli::Cli::try_parse_from([
            "sonarr",
            "episodes",
            "monitor",
            "--episode-ids",
            "101,102",
            "false",
        ])
        .expect("parse episodes monitor");
        let crate::cli::Command::Episodes {
            command:
                EpisodeCommand::Monitor {
                    episode_ids,
                    monitored,
                },
        } = cli.command
        else {
            panic!("expected `episodes monitor`");
        };
        assert_eq!(episode_ids, crate::utils::test_ids::ids([101, 102]));
        assert!(!monitored);
    }

    #[test]
    fn monitor_requires_episode_ids() {
        assert!(
            crate::cli::Cli::try_parse_from(["sonarr", "episodes", "monitor", "true"]).is_err()
        );
    }
}
