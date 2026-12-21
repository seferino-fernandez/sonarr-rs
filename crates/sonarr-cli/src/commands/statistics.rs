//! `sonarr statistics`: library-wide series, episode and file counts
//! (Sonarr v5; only compiled with the `v5` feature).

use clap::Args;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::statistics;
use sonarr_core::SonarrClient;
use sonarr_core::client::StatisticsQuery;
use sonarr_core::models::{SeriesTypes, StatisticsResource};

use crate::output::detail::{DetailView, push_field};
use crate::output::{self, Outcome, OutputFormat, flat, format, opt};
use crate::utils::filters::switch;

/// `statistics` subcommands.
#[derive(clap::Subcommand)]
pub(crate) enum StatisticsCommand {
    /// Show library-wide counts.
    Get(StatisticsArgs),
}

/// `statistics get` filters. Each list filter repeats; its `*-not` switch
/// counts the series that do not match it instead.
#[derive(Args)]
pub(crate) struct StatisticsArgs {
    #[command(flatten)]
    root_folders: RootFolderFilter,
    #[command(flatten)]
    tags: TagFilter,
    #[command(flatten)]
    quality_profiles: QualityProfileFilter,
    /// `true` to count only monitored series, `false` only unmonitored ones.
    #[arg(long)]
    monitored: Option<bool>,
    #[command(flatten)]
    series_types: SeriesTypeFilter,
}

/// The `--root-folder-path` filter and its inversion.
#[derive(Args)]
struct RootFolderFilter {
    /// Restrict to a root folder path (repeatable).
    #[arg(id = "root_folder_path", long = "root-folder-path", value_name = "ROOT_FOLDER_PATH", action = clap::ArgAction::Append)]
    paths: Vec<String>,
    /// Count the series outside the `--root-folder-path` folders instead.
    #[arg(id = "root_folder_paths_not", long = "root-folder-paths-not")]
    not: bool,
}

/// The `--tag-id` filter and its inversion.
#[derive(Args)]
struct TagFilter {
    /// Restrict to a tag id (repeatable).
    #[arg(id = "tag_id", long = "tag-id", value_name = "TAG_ID", action = clap::ArgAction::Append)]
    ids: Vec<sonarr_core::models::TagId>,
    /// Count the series without the `--tag-id` tags instead.
    #[arg(id = "tag_ids_not", long = "tag-ids-not")]
    not: bool,
}

/// The `--quality-profile-id` filter and its inversion.
#[derive(Args)]
struct QualityProfileFilter {
    /// Restrict to a quality profile id (repeatable).
    #[arg(id = "quality_profile_id", long = "quality-profile-id", value_name = "QUALITY_PROFILE_ID", action = clap::ArgAction::Append)]
    ids: Vec<sonarr_core::models::QualityProfileId>,
    /// Count the series outside the `--quality-profile-id` profiles instead.
    #[arg(id = "quality_profile_ids_not", long = "quality-profile-ids-not")]
    not: bool,
}

/// The `--series-type` filter and its inversion.
#[derive(Args)]
struct SeriesTypeFilter {
    /// Restrict to a series type (repeatable).
    #[arg(id = "series_type", long = "series-type", value_name = "SERIES_TYPE", value_enum, action = clap::ArgAction::Append)]
    types: Vec<SeriesTypes>,
    /// Count the series not of the `--series-type` types instead.
    #[arg(id = "series_types_not", long = "series-types-not")]
    not: bool,
}

impl StatisticsArgs {
    /// The filters as the core query; an unset switch is not sent.
    fn query(&self) -> StatisticsQuery {
        StatisticsQuery {
            root_folder_paths: self.root_folders.paths.clone(),
            root_folder_paths_not: switch(self.root_folders.not),
            tag_ids: self.tags.ids.clone(),
            tag_ids_not: switch(self.tags.not),
            quality_profile_ids: self.quality_profiles.ids.clone(),
            quality_profile_ids_not: switch(self.quality_profiles.not),
            monitored: self.monitored,
            series_types: self.series_types.types.clone(),
            series_types_not: switch(self.series_types.not),
        }
    }
}

/// Runs `sonarr statistics get`.
pub(crate) async fn run(
    args: &StatisticsArgs,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    let found = statistics::Get::call(client, args.query()).await?;
    Ok(Outcome::detail(move |format, out| {
        render(&found, format, out)
    }))
}

fn render(
    statistics: &StatisticsResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&StatisticsView { statistics }, output, None, out)
}

/// The CSV columns, one per scalar count.
const HEADERS: [&str; 19] = [
    "Series",
    "Monitored Series",
    "Completed Series",
    "Continuing Series",
    "Ended Series",
    "Upcoming Series",
    "Deleted Series",
    "Standard Series",
    "Daily Series",
    "Anime Series",
    "Seasons",
    "Completed Seasons",
    "Episodes",
    "Monitored Episodes",
    "Downloaded Episodes",
    "Missing Episodes",
    "Unaired Episodes",
    "Episode Files",
    "Size On Disk",
];

struct StatisticsView<'a> {
    statistics: &'a StatisticsResource,
}
impl output::Render for StatisticsView<'_> {
    type Data = StatisticsResource;
    fn data(&self) -> &Self::Data {
        self.statistics
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        HEADERS.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        let s = self.statistics;
        vec![vec![
            opt(s.series_count.as_ref()),
            opt(s.monitored_series_count.as_ref()),
            opt(s.completed_series_count.as_ref()),
            opt(s.continuing_series_count.as_ref()),
            opt(s.ended_series_count.as_ref()),
            opt(s.upcoming_series_count.as_ref()),
            opt(s.deleted_series_count.as_ref()),
            opt(s.standard_series_count.as_ref()),
            opt(s.daily_series_count.as_ref()),
            opt(s.anime_series_count.as_ref()),
            opt(s.season_count.as_ref()),
            opt(s.completed_season_count.as_ref()),
            opt(s.total_episode_count.as_ref()),
            opt(s.monitored_episode_count.as_ref()),
            opt(s.downloaded_episode_count.as_ref()),
            opt(s.missing_episode_count.as_ref()),
            opt(s.unaired_episode_count.as_ref()),
            opt(s.episode_file_count.as_ref()),
            opt(s.size_on_disk.as_ref()),
        ]]
    }
    fn detail(&self, color: bool) -> crate::error::Result<Option<String>> {
        Ok(Some(render_detail(self.statistics, color)))
    }
}

/// A count with thousands separators, empty when absent.
fn count(value: Option<i32>) -> String {
    value.map_or_else(String::new, |n| format::thousands(i64::from(n)))
}

/// The table-mode statistics card: grouped counts, then one sub-table per
/// breakdown the server sent.
fn render_detail(s: &StatisticsResource, color: bool) -> String {
    let mut view = DetailView::new("Library statistics");

    push_counts(&mut view, s);
    push_breakdowns(&mut view, s);
    view.render(color)
}

/// The grouped series, season, episode and file counts.
fn push_counts(view: &mut DetailView, s: &StatisticsResource) {
    let mut series = Vec::new();
    push_field(&mut series, "Total", count(s.series_count));
    push_field(&mut series, "Monitored", count(s.monitored_series_count));
    push_field(&mut series, "Completed", count(s.completed_series_count));
    push_field(&mut series, "Continuing", count(s.continuing_series_count));
    push_field(&mut series, "Ended", count(s.ended_series_count));
    push_field(&mut series, "Upcoming", count(s.upcoming_series_count));
    push_field(&mut series, "Deleted", count(s.deleted_series_count));
    push_field(&mut series, "Standard", count(s.standard_series_count));
    push_field(&mut series, "Daily", count(s.daily_series_count));
    push_field(&mut series, "Anime", count(s.anime_series_count));
    if !series.is_empty() {
        view.fields(Some("Series"), series);
    }

    let mut seasons = Vec::new();
    push_field(&mut seasons, "Total", count(s.season_count));
    push_field(&mut seasons, "Completed", count(s.completed_season_count));
    if !seasons.is_empty() {
        view.fields(Some("Seasons"), seasons);
    }

    let mut episodes = Vec::new();
    push_field(&mut episodes, "Total", count(s.total_episode_count));
    push_field(&mut episodes, "Monitored", count(s.monitored_episode_count));
    push_field(
        &mut episodes,
        "Downloaded",
        count(s.downloaded_episode_count),
    );
    push_field(&mut episodes, "Missing", count(s.missing_episode_count));
    push_field(&mut episodes, "Unaired", count(s.unaired_episode_count));
    if !episodes.is_empty() {
        view.fields(Some("Episodes"), episodes);
    }

    let mut files = Vec::new();
    push_field(&mut files, "Episode Files", count(s.episode_file_count));
    push_field(
        &mut files,
        "Size On Disk",
        format::bytes_opt(s.size_on_disk.as_ref()),
    );
    if !files.is_empty() {
        view.fields(Some("Files"), files);
    }
}

/// One sub-table per quality-profile, quality and tag breakdown the server sent.
fn push_breakdowns(view: &mut DetailView, s: &StatisticsResource) {
    if let Some(profiles) = s.quality_profile_statistics.as_ref()
        && !profiles.is_empty()
    {
        let rows = profiles
            .iter()
            .map(|p| {
                vec![
                    opt(p.quality_profile_id.as_ref()),
                    flat(p.name.as_ref()),
                    count(p.series_count),
                    count(p.episode_file_count),
                    format::bytes_opt(p.size_on_disk.as_ref()),
                ]
            })
            .collect();
        view.table(
            Some("Quality Profiles"),
            &["ID", "Name", "Series", "Files", "Size"],
            rows,
            None,
        );
    }

    if let Some(qualities) = s.quality_statistics.as_ref()
        && !qualities.is_empty()
    {
        let rows = qualities
            .iter()
            .map(|q| {
                vec![
                    q.quality
                        .as_ref()
                        .map_or_default(|quality| flat(quality.name.as_ref())),
                    count(q.episode_file_count),
                    format::bytes_opt(q.size_on_disk.as_ref()),
                ]
            })
            .collect();
        view.table(Some("Qualities"), &["Quality", "Files", "Size"], rows, None);
    }

    if let Some(tags) = s.tag_statistics.as_ref()
        && !tags.is_empty()
    {
        let rows = tags
            .iter()
            .map(|t| {
                vec![
                    opt(t.tag_id.as_ref()),
                    flat(t.label.as_ref()),
                    count(t.series_count),
                    count(t.episode_file_count),
                    format::bytes_opt(t.size_on_disk.as_ref()),
                ]
            })
            .collect();
        view.table(
            Some("Tags"),
            &["ID", "Label", "Series", "Files", "Size"],
            rows,
            None,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::render_detail;
    use sonarr_core::models::{SeriesTypes, StatisticsResource};

    fn statistics_args(argv: &[&str]) -> super::StatisticsArgs {
        let cli = crate::cli::Cli::try_parse_from(argv).expect("statistics parses");
        let crate::cli::Command::Statistics {
            command: super::StatisticsCommand::Get(args),
        } = cli.command
        else {
            panic!("expected `statistics`");
        };
        args
    }

    #[test]
    fn no_flags_send_no_filters() {
        let query = statistics_args(&["sonarr", "statistics", "get"]).query();
        assert_eq!(query.root_folder_paths, [] as [String; 0]);
        assert_eq!(query.root_folder_paths_not, None);
        assert_eq!(query.tag_ids, [] as [sonarr_core::models::TagId; 0]);
        assert_eq!(query.tag_ids_not, None);
        assert_eq!(
            query.quality_profile_ids,
            [] as [sonarr_core::models::QualityProfileId; 0]
        );
        assert_eq!(query.quality_profile_ids_not, None);
        assert_eq!(query.monitored, None);
        assert_eq!(query.series_types, [] as [SeriesTypes; 0]);
        assert_eq!(query.series_types_not, None);
    }

    #[test]
    fn repeated_filters_and_not_switches_map_to_the_query() {
        let query = statistics_args(&[
            "sonarr",
            "statistics",
            "get",
            "--root-folder-path",
            "/tv",
            "--root-folder-path",
            "/anime",
            "--root-folder-paths-not",
            "--tag-id",
            "2",
            "--tag-id",
            "5",
            "--tag-ids-not",
            "--quality-profile-id",
            "4",
            "--quality-profile-ids-not",
            "--monitored",
            "false",
            "--series-type",
            "standard",
            "--series-type",
            "anime",
            "--series-types-not",
        ])
        .query();
        assert_eq!(query.root_folder_paths, ["/tv", "/anime"]);
        assert_eq!(query.root_folder_paths_not, Some(true));
        assert_eq!(query.tag_ids, crate::utils::test_ids::ids([2, 5]));
        assert_eq!(query.tag_ids_not, Some(true));
        assert_eq!(query.quality_profile_ids, crate::utils::test_ids::ids([4]));
        assert_eq!(query.quality_profile_ids_not, Some(true));
        assert_eq!(query.monitored, Some(false));
        assert_eq!(
            query.series_types,
            [SeriesTypes::Standard, SeriesTypes::Anime]
        );
        assert_eq!(query.series_types_not, Some(true));
    }

    #[test]
    fn monitored_requires_a_value() {
        assert!(
            crate::cli::Cli::try_parse_from(["sonarr", "statistics", "get", "--monitored"])
                .is_err()
        );
    }

    #[test]
    fn detail_skips_absent_groups_and_breakdowns() {
        let statistics = StatisticsResource {
            series_count: Some(3),
            quality_profile_statistics: None,
            ..Default::default()
        };
        let card = render_detail(&statistics, false);
        assert!(card.starts_with("Library statistics"), "{card}");
        assert!(card.contains("Series"), "{card}");
        assert!(!card.contains("Episodes"), "{card}");
        assert!(!card.contains("Quality Profiles"), "{card}");
    }

    #[test]
    fn detail_color_toggles_ansi() {
        let statistics = StatisticsResource {
            series_count: Some(3),
            ..Default::default()
        };
        assert!(render_detail(&statistics, true).contains('\u{1b}'));
        assert!(!render_detail(&statistics, false).contains('\u{1b}'));
    }
}
