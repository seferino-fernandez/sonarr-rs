//! Calendar, series, episodes and episode files.

#[cfg(feature = "v5")]
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use sonarr_core::client::{CalendarQuery, EpisodeFileQuery, EpisodeQuery, SeriesRange};
use sonarr_core::models::{
    self, AddImportListExclusion, ApplyTags, DeleteFiles, EpisodeFileId, EpisodeFileResource,
    EpisodeId, EpisodeResource, LanguageProfileId, MonitorTypes, NewItemMonitorTypes,
    QualityProfileId, RenameEpisodeResource, SeriesId, SeriesResource, SeriesTypes, TagId, TvdbId,
};
use sonarr_core::requests::{SeasonPass, SeriesBulkDelete, SeriesBulkEdit, SeriesEdits, TagEdit};

use crate::mcp::input;
use crate::mcp::paging::positions;
use crate::mcp::params::{decode_object, decode_objects, default_true, ids};
#[cfg(feature = "v5")]
use crate::mcp::summaries::SeasonSummary;
use crate::mcp::summaries::{
    EpisodeFileSummary, EpisodeSummary, RenamePreviewSummary, SeriesSummary,
};
use crate::mcp::{
    Invalid, Items, McpOperation, Page, PageSize, Projection, Receipt, Record, ResourceParams,
};
use crate::ops::{calendar, episode_files, episodes, series};

/// Arguments of `sonarr_list_calendar`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CalendarArgs {
    /// Start date, `YYYY-MM-DD` or an RFC 3339 timestamp. With `end`
    /// omitted too, the window is today through seven days on.
    #[serde(default)]
    pub start: Option<String>,
    /// End date, `YYYY-MM-DD` or an RFC 3339 timestamp.
    #[serde(default)]
    pub end: Option<String>,
    /// Include unmonitored episodes.
    #[serde(default)]
    pub unmonitored: bool,
    /// Embed each episode's series.
    #[serde(default = "default_true")]
    pub include_series: bool,
    /// Embed each episode's file.
    #[serde(default)]
    pub include_episode_file: Option<bool>,
    /// Include episode images.
    #[serde(default)]
    pub include_episode_images: Option<bool>,
    /// Only series with these tags, by id (`"1"`) or label (`"anime"`).
    #[serde(default)]
    pub tags: Vec<String>,
    /// Return whole episodes instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

/// The instant `date` starts at in UTC.
fn midnight_utc(name: &str, date: jiff::civil::Date) -> Result<jiff::Timestamp, Invalid> {
    date.to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .map(|zoned| zoned.timestamp())
        .map_err(|_error| Invalid(format!("{name} is outside the supported date range")))
}

/// One calendar bound: an RFC 3339 timestamp or a `YYYY-MM-DD` date at UTC
/// midnight.
fn calendar_bound(name: &str, raw: &str) -> Result<jiff::Timestamp, Invalid> {
    if let Ok(time) = raw.parse::<jiff::Timestamp>() {
        return Ok(time);
    }
    let date = jiff::civil::Date::strptime("%Y-%m-%d", raw).map_err(|_error| {
        Invalid(format!(
            "{name} must be YYYY-MM-DD or an RFC 3339 timestamp"
        ))
    })?;
    midnight_utc(name, date)
}

impl McpOperation for calendar::List {
    type Args = CalendarArgs;
    type Shape = bool;
    type Result = Items<Projection<EpisodeSummary, EpisodeResource>>;

    fn params(args: CalendarArgs) -> Result<(CalendarQuery, bool), Invalid> {
        let (start, end) = match (args.start, args.end) {
            (None, None) => {
                let today = jiff::Timestamp::now()
                    .to_zoned_datetime(jiff::tz::TimeZone::UTC)
                    .date();
                let week = today
                    .checked_add(jiff::Span::new().days(7))
                    .unwrap_or(today);
                (
                    Some(midnight_utc("start", today)?),
                    Some(midnight_utc("end", week)?),
                )
            }
            (start, end) => (
                start.map(|raw| calendar_bound("start", &raw)).transpose()?,
                end.map(|raw| calendar_bound("end", &raw)).transpose()?,
            ),
        };
        let query = CalendarQuery {
            start,
            end,
            unmonitored: Some(args.unmonitored),
            include_series: Some(args.include_series),
            include_episode_file: args.include_episode_file,
            include_episode_images: args.include_episode_images,
            tags: args.tags,
        };
        Ok((query, args.verbose))
    }

    fn result(output: Vec<EpisodeResource>, verbose: bool) -> Self::Result {
        Items::project(output, verbose)
    }
}

/// Arguments of `sonarr_list_series`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeriesListArgs {
    /// One-based page number.
    #[serde(default)]
    pub page: Page,
    /// Series per page.
    #[serde(default)]
    pub page_size: PageSize,
    /// Return whole series instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
    /// Only the series with this TVDB id.
    #[serde(default)]
    pub tvdb_id: Option<TvdbId>,
    /// Include season images.
    #[serde(default)]
    pub include_season_images: Option<bool>,
}

impl McpOperation for series::ListPage {
    type Args = SeriesListArgs;
    type Shape = (Page, PageSize, bool);
    type Result = Items<Projection<SeriesSummary, SeriesResource>>;

    fn params(args: SeriesListArgs) -> Result<(series::ListPageParams, Self::Shape), Invalid> {
        let params = series::ListPageParams {
            list: series::ListParams {
                tvdb_id: args.tvdb_id.map(TvdbId::get),
                include_season_images: args.include_season_images,
            },
            range: positions(args.page, args.page_size),
        };
        Ok((params, (args.page, args.page_size, args.verbose)))
    }

    fn result(output: SeriesRange, (page, size, verbose): Self::Shape) -> Self::Result {
        let total = i32::try_from(output.total_records).ok();
        let page_number = i32::try_from(page.get()).ok();
        let page_size = i32::try_from(size.get()).ok();
        Items::project(output.records, verbose).paged(page_number, page_size, total)
    }
}

/// Arguments of `sonarr_get_series`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeriesGetArgs {
    /// The series' id.
    pub id: SeriesId,
    /// Include season images.
    #[serde(default)]
    pub include_season_images: Option<bool>,
}

impl McpOperation for series::Get {
    type Args = SeriesGetArgs;
    type Shape = ();
    type Result = Record<SeriesResource, SeriesSummary>;

    fn params(args: SeriesGetArgs) -> Result<(series::GetParams, ()), Invalid> {
        let params = series::GetParams {
            id: args.id,
            include_season_images: args.include_season_images,
        };
        Ok((params, ()))
    }

    fn result(output: SeriesResource, (): ()) -> Self::Result {
        Record::new(output)
    }
}

/// Arguments of `sonarr_lookup_series`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LookupArgs {
    /// Search term: a title, `tvdb:<id>` or `imdb:tt<id>`.
    #[schemars(length(min = 1))]
    pub term: String,
    /// Return whole series instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

impl McpOperation for series::Lookup {
    type Args = LookupArgs;
    type Shape = bool;
    type Result = Items<Projection<SeriesSummary, SeriesResource>>;

    fn params(args: LookupArgs) -> Result<(String, bool), Invalid> {
        if args.term.trim().is_empty() {
            return Err(Invalid::new("term must not be empty"));
        }
        Ok((args.term, args.verbose))
    }

    fn result(output: Vec<SeriesResource>, verbose: bool) -> Self::Result {
        Items::project(output, verbose)
    }
}

/// Arguments of `sonarr_add_series`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddArgs {
    /// TVDB id of the series to add, from `sonarr_lookup_series`.
    pub tvdb_id: TvdbId,
    /// Quality profile to assign.
    pub quality_profile_id: QualityProfileId,
    /// Root folder path on the Sonarr host.
    pub root_folder: String,
    /// Language profile to assign, on Sonarr v3.
    #[serde(default)]
    pub language_profile_id: Option<LanguageProfileId>,
    /// Monitor the series once added.
    #[serde(default)]
    pub monitored: bool,
}

impl McpOperation for series::Add {
    type Args = AddArgs;
    type Shape = ();
    type Result = Record<SeriesResource, SeriesSummary>;

    fn params(args: AddArgs) -> Result<(series::AddParams, ()), Invalid> {
        let params = series::AddParams {
            lookup: series::AddLookup::Tvdb(args.tvdb_id),
            quality_profile_id: args.quality_profile_id,
            root_folder: args.root_folder,
            language_profile_id: args.language_profile_id,
            monitored: args.monitored,
        };
        Ok((params, ()))
    }

    fn result(output: SeriesResource, (): ()) -> Self::Result {
        Record::new(output)
    }
}

/// Arguments of `sonarr_set_series_monitored`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeriesMonitorArgs {
    /// The series' id.
    pub id: SeriesId,
    /// `true` to monitor, `false` to unmonitor.
    pub monitored: bool,
}

/// Arguments of `sonarr_update_series`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeriesUpdateArgs {
    /// The whole series, as `sonarr_get_series` returns it, edited; it keeps
    /// its `id`.
    pub resource: Value,
    /// Move the series' files when its path changes.
    #[serde(default)]
    pub move_files: bool,
}

impl McpOperation for series::Update {
    type Args = SeriesUpdateArgs;
    type Shape = ();
    type Result = Record<SeriesResource, SeriesSummary>;

    fn params(args: SeriesUpdateArgs) -> Result<(series::UpdateParams, ()), Invalid> {
        let series: SeriesResource = decode_object(args.resource, "resource", "series")?;
        let id = series
            .id
            .ok_or_else(|| Invalid::new("resource: a series update needs the series id"))?;
        let params = series::UpdateParams {
            id,
            series,
            move_files: args.move_files,
        };
        Ok((params, ()))
    }

    fn result(output: SeriesResource, (): ()) -> Self::Result {
        Record::new(output)
    }
}

impl McpOperation for series::SetMonitored {
    type Args = SeriesMonitorArgs;
    type Shape = ();
    type Result = Record<SeriesResource, SeriesSummary>;

    fn params(args: SeriesMonitorArgs) -> Result<((SeriesId, bool), ()), Invalid> {
        Ok(((args.id, args.monitored), ()))
    }

    fn result(output: SeriesResource, (): ()) -> Self::Result {
        Record::new(output)
    }
}

/// One season's monitored flag in a season pass.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeasonPassSeason {
    /// Season number; 0 is specials.
    pub season_number: i32,
    /// `true` to monitor the season, `false` to unmonitor it.
    pub monitored: bool,
}

/// One series in a season pass.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeasonPassSeries {
    /// The series' id.
    pub id: SeriesId,
    /// Series-level monitored flag; unchanged when omitted.
    #[serde(default)]
    pub monitored: Option<bool>,
    /// Seasons to set; without `monitor`, unlisted seasons are unchanged.
    #[serde(default)]
    pub seasons: Option<Vec<SeasonPassSeason>>,
}

/// Arguments of `sonarr_set_season_monitoring`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeasonPassArgs {
    /// Series whose series and season flags to set; at least one.
    #[schemars(length(min = 1))]
    pub series: Vec<SeasonPassSeries>,
    /// Also rewrite episode monitoring for each listed series; Sonarr then
    /// recomputes every season flag. Episodes are unchanged when omitted.
    #[serde(default, deserialize_with = "input::option")]
    pub monitor: Option<MonitorTypes>,
    /// With `monitor`, leave episodes that have a file unchanged.
    #[serde(default)]
    pub ignore_episodes_with_files: Option<bool>,
    /// With `monitor`, leave episodes without a file unchanged.
    #[serde(default)]
    pub ignore_episodes_without_files: Option<bool>,
}

impl McpOperation for series::SeasonPass {
    type Args = SeasonPassArgs;
    type Shape = Vec<SeriesId>;
    type Result = Receipt;

    fn params(args: SeasonPassArgs) -> Result<(SeasonPass, Vec<SeriesId>), Invalid> {
        let ids = ids(
            "series",
            args.series.iter().map(|series| series.id).collect(),
        )?;
        let monitoring_options = (args.monitor.is_some()
            || args.ignore_episodes_with_files.is_some()
            || args.ignore_episodes_without_files.is_some())
        .then(|| models::MonitoringOptions {
            monitor: args.monitor,
            ignore_episodes_with_files: args.ignore_episodes_with_files,
            ignore_episodes_without_files: args.ignore_episodes_without_files,
            extra: models::UnknownFields::default(),
        });
        let series = args
            .series
            .into_iter()
            .map(|series| models::SeasonPassSeriesResource {
                id: Some(series.id),
                monitored: series.monitored,
                seasons: series.seasons.map(|seasons| {
                    seasons
                        .into_iter()
                        .map(|season| models::SeasonResource {
                            season_number: Some(season.season_number),
                            monitored: Some(season.monitored),
                            ..models::SeasonResource::default()
                        })
                        .collect()
                }),
                extra: models::UnknownFields::default(),
            })
            .collect();
        let pass = SeasonPass::new(models::SeasonPassResource {
            series: Some(series),
            monitoring_options,
            extra: models::UnknownFields::default(),
        })?;
        Ok((pass, ids))
    }

    fn result((): (), ids: Vec<SeriesId>) -> Receipt {
        Receipt::ids(ids)
    }
}

/// Arguments of `sonarr_update_season`.
#[cfg(feature = "v5")]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeasonUpdateArgs {
    /// The series' id.
    pub series_id: SeriesId,
    /// The season object from the series' `seasons`, edited; it keeps its
    /// `seasonNumber`.
    pub season: Value,
}

#[cfg(feature = "v5")]
impl McpOperation for series::UpdateSeason {
    type Args = SeasonUpdateArgs;
    type Shape = ();
    type Result = Record<models::SeasonResource, SeasonSummary>;

    fn params(args: SeasonUpdateArgs) -> Result<((SeriesId, models::SeasonResource), ()), Invalid> {
        let season = decode_object(args.season, "season", "season")?;
        Ok(((args.series_id, season), ()))
    }

    fn result(output: models::SeasonResource, (): ()) -> Self::Result {
        Record::new(output)
    }
}

/// Arguments of `sonarr_delete_series`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeriesDeleteArgs {
    /// The series' id.
    pub id: SeriesId,
    /// Also delete the series' files from disk.
    #[serde(default)]
    pub delete_files: DeleteFiles,
    /// Also exclude the series from import lists.
    #[serde(default)]
    pub add_import_list_exclusion: AddImportListExclusion,
}

impl McpOperation for series::Delete {
    type Args = SeriesDeleteArgs;
    type Shape = SeriesId;
    type Result = Receipt;

    fn params(args: SeriesDeleteArgs) -> Result<(series::DeleteParams, SeriesId), Invalid> {
        let params = series::DeleteParams {
            id: args.id,
            delete_files: args.delete_files,
            add_import_list_exclusion: args.add_import_list_exclusion,
        };
        Ok((params, args.id))
    }

    fn result((): (), id: SeriesId) -> Receipt {
        Receipt::ids([id])
    }
}

/// Arguments of `sonarr_bulk_edit_series`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeriesBulkEditArgs {
    /// Ids of the series to edit; at least one.
    #[schemars(length(min = 1))]
    pub ids: Vec<SeriesId>,
    /// Monitor the series.
    #[serde(default)]
    pub monitored: Option<bool>,
    /// Which newly discovered episodes to monitor.
    #[serde(default, deserialize_with = "input::option")]
    pub monitor_new_items: Option<NewItemMonitorTypes>,
    /// Quality profile to assign.
    #[serde(default)]
    pub quality_profile_id: Option<QualityProfileId>,
    /// Numbering style to assign.
    #[serde(default, deserialize_with = "input::option")]
    pub series_type: Option<SeriesTypes>,
    /// Keep each season in its own folder.
    #[serde(default)]
    pub season_folder: Option<bool>,
    /// Root folder path to assign.
    #[serde(default)]
    pub root_folder: Option<String>,
    /// Move the files to the assigned root folder.
    #[serde(default)]
    pub move_files: Option<bool>,
    /// Tags to apply, together with `apply_tags`.
    #[serde(default)]
    pub tags: Option<Vec<TagId>>,
    /// How to apply `tags`, together with `tags`.
    #[serde(default, deserialize_with = "input::option")]
    pub apply_tags: Option<ApplyTags>,
}

impl McpOperation for series::BulkEdit {
    type Args = SeriesBulkEditArgs;
    type Shape = ();
    type Result = Items<SeriesSummary>;

    fn params(args: SeriesBulkEditArgs) -> Result<(SeriesBulkEdit, ()), Invalid> {
        let edit = SeriesBulkEdit::new(
            sonarr_core::requests::Ids::new("ids", args.ids)?,
            TagEdit::new(args.tags, args.apply_tags)?,
            SeriesEdits {
                monitored: args.monitored,
                monitor_new_items: args.monitor_new_items,
                quality_profile_id: args.quality_profile_id,
                series_type: args.series_type,
                season_folder: args.season_folder,
                root_folder_path: args.root_folder,
                move_files: args.move_files.unwrap_or(false),
            },
        )?;
        Ok((edit, ()))
    }

    fn result(output: Vec<SeriesResource>, (): ()) -> Self::Result {
        output
            .into_iter()
            .map(Into::into)
            .collect::<Vec<_>>()
            .into()
    }
}

/// Arguments of `sonarr_bulk_delete_series`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeriesBulkDeleteArgs {
    /// Ids of the series to delete; at least one.
    #[schemars(length(min = 1))]
    pub ids: Vec<SeriesId>,
    /// Also delete the series' files from disk.
    #[serde(default)]
    pub delete_files: DeleteFiles,
    /// Also exclude the series from import lists.
    #[serde(default)]
    pub add_import_list_exclusion: AddImportListExclusion,
}

impl McpOperation for series::BulkDelete {
    type Args = SeriesBulkDeleteArgs;
    type Shape = Vec<SeriesId>;
    type Result = Receipt;

    fn params(args: SeriesBulkDeleteArgs) -> Result<(SeriesBulkDelete, Vec<SeriesId>), Invalid> {
        let ids = sonarr_core::requests::Ids::new("ids", args.ids)?;
        let receipt = ids.clone().into_vec();
        let delete = SeriesBulkDelete::new(ids, args.delete_files, args.add_import_list_exclusion);
        Ok((delete, receipt))
    }

    fn result((): (), ids: Vec<SeriesId>) -> Receipt {
        Receipt::ids(ids)
    }
}

/// Arguments of `sonarr_preview_series_rename`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenamePreviewArgs {
    /// The series' id.
    pub series_id: SeriesId,
    /// Only this season; 0 is specials.
    #[serde(default)]
    pub season_number: Option<i32>,
    /// Return whole previews instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

impl McpOperation for series::RenamePreview {
    type Args = RenamePreviewArgs;
    type Shape = bool;
    type Result = Items<Projection<RenamePreviewSummary, RenameEpisodeResource>>;

    fn params(args: RenamePreviewArgs) -> Result<((SeriesId, Option<i32>), bool), Invalid> {
        Ok(((args.series_id, args.season_number), args.verbose))
    }

    fn result(output: Vec<RenameEpisodeResource>, verbose: bool) -> Self::Result {
        Items::project(output, verbose)
    }
}

/// Arguments of `sonarr_list_episodes`; Sonarr needs `series_id`,
/// `episode_ids` or `episode_file_id`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EpisodeListArgs {
    /// The series whose episodes to list.
    #[serde(default)]
    pub series_id: Option<SeriesId>,
    /// Only this season of the series.
    #[serde(default)]
    pub season_number: Option<i32>,
    /// These episodes.
    #[serde(default)]
    pub episode_ids: Vec<EpisodeId>,
    /// The episodes of this episode file.
    #[serde(default)]
    pub episode_file_id: Option<EpisodeFileId>,
    /// Embed each episode's series.
    #[serde(default)]
    pub include_series: Option<bool>,
    /// Embed each episode's file.
    #[serde(default)]
    pub include_episode_file: Option<bool>,
    /// Include episode images.
    #[serde(default)]
    pub include_images: Option<bool>,
    /// Return whole episodes instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

impl McpOperation for episodes::List {
    type Args = EpisodeListArgs;
    type Shape = bool;
    type Result = Items<Projection<EpisodeSummary, EpisodeResource>>;

    fn params(args: EpisodeListArgs) -> Result<(EpisodeQuery, bool), Invalid> {
        let query = EpisodeQuery {
            series_id: args.series_id,
            season_number: args.season_number,
            episode_ids: args.episode_ids,
            episode_file_id: args.episode_file_id,
            include_series: args.include_series,
            include_episode_file: args.include_episode_file,
            include_images: args.include_images,
        };
        Ok((query, args.verbose))
    }

    fn result(output: Vec<EpisodeResource>, verbose: bool) -> Self::Result {
        Items::project(output, verbose)
    }
}

/// Arguments of `sonarr_set_episodes_monitored`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EpisodesMonitorArgs {
    /// Ids of the episodes to update; at least one.
    #[schemars(length(min = 1))]
    pub episode_ids: Vec<EpisodeId>,
    /// `true` to monitor, `false` to unmonitor.
    pub monitored: bool,
}

impl McpOperation for episodes::SetMonitored {
    type Args = EpisodesMonitorArgs;
    type Shape = ();
    type Result = Items<EpisodeSummary>;

    fn params(args: EpisodesMonitorArgs) -> Result<((Vec<EpisodeId>, bool), ()), Invalid> {
        Ok(((ids("episode_ids", args.episode_ids)?, args.monitored), ()))
    }

    fn result(output: Vec<EpisodeResource>, (): ()) -> Self::Result {
        output
            .into_iter()
            .map(Into::into)
            .collect::<Vec<_>>()
            .into()
    }
}

/// Arguments of `sonarr_list_episode_files`; Sonarr needs `series_id` or
/// `episode_file_ids`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EpisodeFileListArgs {
    /// The series whose episode files to list.
    #[serde(default)]
    pub series_id: Option<SeriesId>,
    /// These episode files.
    #[serde(default)]
    pub episode_file_ids: Vec<EpisodeFileId>,
    /// Return whole episode files instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

impl McpOperation for episode_files::List {
    type Args = EpisodeFileListArgs;
    type Shape = bool;
    type Result = Items<Projection<EpisodeFileSummary, EpisodeFileResource>>;

    fn params(args: EpisodeFileListArgs) -> Result<(EpisodeFileQuery, bool), Invalid> {
        let query = EpisodeFileQuery {
            series_id: args.series_id,
            episode_file_ids: args.episode_file_ids,
        };
        Ok((query, args.verbose))
    }

    fn result(output: Vec<EpisodeFileResource>, verbose: bool) -> Self::Result {
        Items::project(output, verbose)
    }
}

impl McpOperation for episode_files::BulkUpdate {
    type Args = ResourceParams;
    type Shape = ();
    type Result = Items<EpisodeFileSummary>;

    fn params(args: ResourceParams) -> Result<(Vec<EpisodeFileResource>, ()), Invalid> {
        Ok((
            decode_objects(args.resource, "resource", "episode file")?,
            (),
        ))
    }

    fn result(output: Vec<EpisodeFileResource>, (): ()) -> Self::Result {
        output
            .into_iter()
            .map(Into::into)
            .collect::<Vec<_>>()
            .into()
    }
}

ids_args!(EpisodeFileIds, EpisodeFileId, "episode files");

impl McpOperation for episode_files::BulkDelete {
    type Args = EpisodeFileIds;
    type Shape = Vec<EpisodeFileId>;
    type Result = Receipt;

    fn params(args: EpisodeFileIds) -> Result<(Vec<EpisodeFileId>, Vec<EpisodeFileId>), Invalid> {
        let ids = ids("ids", args.ids)?;
        Ok((ids.clone(), ids))
    }

    fn result((): (), ids: Vec<EpisodeFileId>) -> Receipt {
        Receipt::ids(ids)
    }
}

get_face!(
    episodes::Get => EpisodeSummary,
    episode_files::Get => EpisodeFileSummary,
);
resource_face!(episode_files::Update => EpisodeFileSummary, "episode file");
by_id_face!(episode_files::Delete);
