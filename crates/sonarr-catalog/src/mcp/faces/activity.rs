//! Wanted lists, the queue, history, the blocklist, releases, manual imports
//! and statistics.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
#[cfg(feature = "v5")]
use sonarr_core::client::StatisticsQuery;
use sonarr_core::client::{
    BlocklistQuery, HistoryQuery, ManualImportQuery, QueueQuery, WantedCutoffQuery,
    WantedMissingQuery,
};
use sonarr_core::models::{
    Blocklist, BlocklistResource, CommandResource, DownloadProtocol, EpisodeHistoryEventType,
    EpisodeId, EpisodeResource, HistoryResource, ImportMode, IndexerId, ManualImportFile,
    ManualImportReprocessResource, ManualImportResource, ParseResource, QueueItemId, QueueResource,
    QueueStatus, ReleaseResource, RemoveFromClient, SeriesId, SkipRedownload, SortDirection,
};
#[cfg(feature = "v5")]
use sonarr_core::models::{QualityProfileId, SeriesTypes, StatisticsResource, TagId};
use sonarr_core::requests::manual_import_files;

use crate::mcp::input;
use crate::mcp::paging::paging;
use crate::mcp::params::{decode, default_true, ids};
use crate::mcp::summaries::{
    BlocklistSummary, CommandSummary, EpisodeSummary, HistorySummary, ManualImportSummary,
    ParseSummary, QueueStatusSummary, QueueSummary, ReleaseSummary,
};
#[cfg(feature = "v5")]
use crate::mcp::summaries::{ReleaseDecisionSummary, StatisticsSummary};
use crate::mcp::{Invalid, Items, McpOperation, Page, PageSize, Projection, Receipt, Record};
use crate::ops::{self, blocklist, history, manual_import, queue, releases, wanted};

/// Arguments of `sonarr_list_wanted_missing`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WantedMissingArgs {
    /// One-based page number.
    #[serde(default)]
    pub page: Page,
    /// Episodes per page.
    #[serde(default)]
    pub page_size: PageSize,
    /// Sort key, such as `airDateUtc`.
    #[serde(default)]
    pub sort_key: Option<String>,
    /// Sort direction.
    #[serde(default, deserialize_with = "input::option")]
    pub sort_direction: Option<SortDirection>,
    /// Only monitored (`true`) or unmonitored (`false`) episodes.
    #[serde(default)]
    pub monitored: Option<bool>,
    /// Embed each episode's series.
    #[serde(default = "default_true")]
    pub include_series: bool,
    /// Include episode images.
    #[serde(default)]
    pub include_images: Option<bool>,
    /// Return whole episodes instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

type EpisodePage = Items<Projection<EpisodeSummary, EpisodeResource>>;

fn episode_page(
    output: sonarr_core::models::EpisodeResourcePagingResource,
    verbose: bool,
) -> EpisodePage {
    Items::project(output.records.unwrap_or_default(), verbose).paged(
        output.page,
        output.page_size,
        output.total_records,
    )
}

impl McpOperation for wanted::Missing {
    type Args = WantedMissingArgs;
    type Shape = bool;
    type Result = EpisodePage;

    fn params(args: WantedMissingArgs) -> Result<(ops::Page<WantedMissingQuery>, bool), Invalid> {
        let page = ops::Page {
            paging: paging(
                args.page,
                args.page_size,
                args.sort_key,
                args.sort_direction,
            ),
            query: WantedMissingQuery {
                monitored: args.monitored,
                include_series: Some(args.include_series),
                include_images: args.include_images,
            },
        };
        Ok((page, args.verbose))
    }

    fn result(output: Self::Output, verbose: bool) -> EpisodePage {
        episode_page(output, verbose)
    }
}

/// Arguments of `sonarr_list_wanted_cutoff`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WantedCutoffArgs {
    /// One-based page number.
    #[serde(default)]
    pub page: Page,
    /// Episodes per page.
    #[serde(default)]
    pub page_size: PageSize,
    /// Sort key, such as `airDateUtc`.
    #[serde(default)]
    pub sort_key: Option<String>,
    /// Sort direction.
    #[serde(default, deserialize_with = "input::option")]
    pub sort_direction: Option<SortDirection>,
    /// Only monitored (`true`) or unmonitored (`false`) episodes.
    #[serde(default)]
    pub monitored: Option<bool>,
    /// Embed each episode's series.
    #[serde(default = "default_true")]
    pub include_series: bool,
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

impl McpOperation for wanted::Cutoff {
    type Args = WantedCutoffArgs;
    type Shape = bool;
    type Result = EpisodePage;

    fn params(args: WantedCutoffArgs) -> Result<(ops::Page<WantedCutoffQuery>, bool), Invalid> {
        let page = ops::Page {
            paging: paging(
                args.page,
                args.page_size,
                args.sort_key,
                args.sort_direction,
            ),
            query: WantedCutoffQuery {
                monitored: args.monitored,
                include_series: Some(args.include_series),
                include_episode_file: args.include_episode_file,
                include_images: args.include_images,
            },
        };
        Ok((page, args.verbose))
    }

    fn result(output: Self::Output, verbose: bool) -> EpisodePage {
        episode_page(output, verbose)
    }
}

/// Arguments of `sonarr_list_queue`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QueueListArgs {
    /// One-based page number.
    #[serde(default)]
    pub page: Page,
    /// Items per page.
    #[serde(default)]
    pub page_size: PageSize,
    /// Sort key, such as `timeleft`.
    #[serde(default)]
    pub sort_key: Option<String>,
    /// Sort direction.
    #[serde(default, deserialize_with = "input::option")]
    pub sort_direction: Option<SortDirection>,
    /// Only items of these series.
    #[serde(default)]
    pub series_ids: Vec<SeriesId>,
    /// Only items in these states.
    #[serde(default, deserialize_with = "input::list")]
    pub status: Vec<QueueStatus>,
    /// Only items of this download protocol.
    #[serde(default, deserialize_with = "input::option")]
    pub protocol: Option<DownloadProtocol>,
    /// Only items in these languages, by language id.
    #[serde(default)]
    pub languages: Vec<i32>,
    /// Only items of these qualities, by quality id.
    #[serde(default)]
    pub quality: Vec<i32>,
    /// Include items Sonarr cannot match to a series.
    #[serde(default)]
    pub include_unknown_series_items: Option<bool>,
    /// Embed each item's series.
    #[serde(default = "default_true")]
    pub include_series: bool,
    /// Embed each item's episode.
    #[serde(default = "default_true")]
    pub include_episode: bool,
    /// Return whole items instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

impl McpOperation for queue::List {
    type Args = QueueListArgs;
    type Shape = bool;
    type Result = Items<Projection<QueueSummary, QueueResource>>;

    fn params(args: QueueListArgs) -> Result<(ops::Page<QueueQuery>, bool), Invalid> {
        let page = ops::Page {
            paging: paging(
                args.page,
                args.page_size,
                args.sort_key,
                args.sort_direction,
            ),
            query: QueueQuery {
                series_ids: args.series_ids,
                include_unknown_series_items: args.include_unknown_series_items,
                include_series: Some(args.include_series),
                include_episode: Some(args.include_episode),
                protocol: args.protocol,
                languages: args.languages,
                quality: args.quality,
                status: args.status,
            },
        };
        Ok((page, args.verbose))
    }

    fn result(output: Self::Output, verbose: bool) -> Self::Result {
        Items::project(output.records.unwrap_or_default(), verbose).paged(
            output.page,
            output.page_size,
            output.total_records,
        )
    }
}

record_face!(queue::Status => QueueStatusSummary);
by_id_face!(queue::Grab, blocklist::Remove, history::Retry);

ids_args!(QueueItemIds, QueueItemId, "queue items");

impl McpOperation for queue::BulkGrab {
    type Args = QueueItemIds;
    type Shape = Vec<QueueItemId>;
    type Result = Receipt;

    fn params(args: QueueItemIds) -> Result<(Vec<QueueItemId>, Vec<QueueItemId>), Invalid> {
        let ids = ids("ids", args.ids)?;
        Ok((ids.clone(), ids))
    }

    fn result((): (), ids: Vec<QueueItemId>) -> Receipt {
        Receipt::ids(ids)
    }
}

/// Arguments of `sonarr_remove_queue_item`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QueueRemoveArgs {
    /// The queue item's id.
    pub id: QueueItemId,
    /// Also remove the download from the download client.
    pub remove_from_client: Option<RemoveFromClient>,
    /// Add the release to the blocklist.
    #[serde(default)]
    pub blocklist: Blocklist,
    /// Do not search for a replacement.
    #[serde(default)]
    pub skip_redownload: SkipRedownload,
    /// With `remove_from_client: false`, change the download's category so
    /// the client marks it imported.
    #[serde(default)]
    pub change_category: Option<bool>,
}

impl McpOperation for queue::Remove {
    type Args = QueueRemoveArgs;
    type Shape = QueueItemId;
    type Result = Receipt;

    fn params(
        args: QueueRemoveArgs,
    ) -> Result<((QueueItemId, queue::Removal), QueueItemId), Invalid> {
        let removal = queue::Removal {
            remove_from_client: args.remove_from_client,
            blocklist: args.blocklist,
            skip_redownload: args.skip_redownload,
            change_category: args.change_category,
        };
        Ok(((args.id, removal), args.id))
    }

    fn result((): (), id: QueueItemId) -> Receipt {
        Receipt::ids([id])
    }
}

/// Arguments of `sonarr_remove_queue_items`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QueueBulkRemoveArgs {
    /// Ids of the queue items; at least one.
    #[schemars(length(min = 1))]
    pub ids: Vec<QueueItemId>,
    /// Also remove the downloads from the download client.
    pub remove_from_client: Option<RemoveFromClient>,
    /// Add the releases to the blocklist.
    #[serde(default)]
    pub blocklist: Blocklist,
    /// Do not search for replacements.
    #[serde(default)]
    pub skip_redownload: SkipRedownload,
    /// With `remove_from_client: false`, change the downloads' category so
    /// the client marks them imported.
    #[serde(default)]
    pub change_category: Option<bool>,
}

impl McpOperation for queue::BulkRemove {
    type Args = QueueBulkRemoveArgs;
    type Shape = Vec<QueueItemId>;
    type Result = Receipt;

    fn params(
        args: QueueBulkRemoveArgs,
    ) -> Result<((Vec<QueueItemId>, queue::Removal), Vec<QueueItemId>), Invalid> {
        let ids = ids("ids", args.ids)?;
        let removal = queue::Removal {
            remove_from_client: args.remove_from_client,
            blocklist: args.blocklist,
            skip_redownload: args.skip_redownload,
            change_category: args.change_category,
        };
        Ok(((ids.clone(), removal), ids))
    }

    fn result((): (), ids: Vec<QueueItemId>) -> Receipt {
        Receipt::ids(ids)
    }
}

/// Arguments of `sonarr_list_history`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HistoryListArgs {
    /// One-based page number.
    #[serde(default)]
    pub page: Page,
    /// Records per page.
    #[serde(default)]
    pub page_size: PageSize,
    /// Sort key, such as `date`.
    #[serde(default)]
    pub sort_key: Option<String>,
    /// Sort direction.
    #[serde(default, deserialize_with = "input::option")]
    pub sort_direction: Option<SortDirection>,
    /// Only records of these series.
    #[serde(default)]
    pub series_ids: Vec<SeriesId>,
    /// Only records of this episode.
    #[serde(default)]
    pub episode_id: Option<EpisodeId>,
    /// Only records of these event types.
    #[serde(default, deserialize_with = "input::list")]
    pub event_types: Vec<EpisodeHistoryEventType>,
    /// Only records of this download-client download id.
    #[serde(default)]
    pub download_id: Option<String>,
    /// Only records in these languages, by language id.
    #[serde(default)]
    pub languages: Vec<i32>,
    /// Only records of these qualities, by quality id.
    #[serde(default)]
    pub quality: Vec<i32>,
    /// Embed each record's series.
    #[serde(default = "default_true")]
    pub include_series: bool,
    /// Embed each record's episode.
    #[serde(default = "default_true")]
    pub include_episode: bool,
    /// Return whole records instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

impl McpOperation for history::List {
    type Args = HistoryListArgs;
    type Shape = bool;
    type Result = Items<Projection<HistorySummary, HistoryResource>>;

    fn params(args: HistoryListArgs) -> Result<(ops::Page<HistoryQuery>, bool), Invalid> {
        let page = ops::Page {
            paging: paging(
                args.page,
                args.page_size,
                args.sort_key,
                args.sort_direction,
            ),
            query: HistoryQuery {
                series_ids: args.series_ids,
                episode_id: args.episode_id,
                include_series: Some(args.include_series),
                include_episode: Some(args.include_episode),
                event_types: args.event_types,
                download_id: args.download_id,
                languages: args.languages,
                quality: args.quality,
            },
        };
        Ok((page, args.verbose))
    }

    fn result(output: Self::Output, verbose: bool) -> Self::Result {
        Items::project(output.records.unwrap_or_default(), verbose).paged(
            output.page,
            output.page_size,
            output.total_records,
        )
    }
}

/// Arguments of `sonarr_list_history_by_series`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeriesHistoryArgs {
    /// The series' id.
    pub series_id: SeriesId,
    /// Only this season; 0 is specials.
    #[serde(default)]
    pub season_number: Option<i32>,
    /// Only records of this event type.
    #[serde(default, deserialize_with = "input::option")]
    pub event_type: Option<EpisodeHistoryEventType>,
    /// Embed each record's series.
    #[serde(default)]
    pub include_series: Option<bool>,
    /// Embed each record's episode.
    #[serde(default)]
    pub include_episode: Option<bool>,
    /// Return whole records instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

impl McpOperation for history::Series {
    type Args = SeriesHistoryArgs;
    type Shape = bool;
    type Result = Items<Projection<HistorySummary, HistoryResource>>;

    fn params(args: SeriesHistoryArgs) -> Result<(history::SeriesHistory, bool), Invalid> {
        let params = history::SeriesHistory {
            series_id: args.series_id,
            season_number: args.season_number,
            filter: history::HistoryFilter {
                event_type: args.event_type,
                include_series: args.include_series,
                include_episode: args.include_episode,
            },
        };
        Ok((params, args.verbose))
    }

    fn result(output: Vec<HistoryResource>, verbose: bool) -> Self::Result {
        Items::project(output, verbose)
    }
}

/// Arguments of `sonarr_list_season_history`.
#[cfg(feature = "v5")]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeasonHistoryArgs {
    /// The series' id.
    pub series_id: SeriesId,
    /// The season; 0 is specials.
    pub season_number: i32,
    /// Only records of this event type.
    #[serde(default, deserialize_with = "input::option")]
    pub event_type: Option<EpisodeHistoryEventType>,
    /// Embed each record's series.
    #[serde(default)]
    pub include_series: Option<bool>,
    /// Embed each record's episode.
    #[serde(default)]
    pub include_episode: Option<bool>,
    /// Return whole records instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

#[cfg(feature = "v5")]
impl McpOperation for history::Season {
    type Args = SeasonHistoryArgs;
    type Shape = bool;
    type Result = Items<Projection<HistorySummary, HistoryResource>>;

    fn params(args: SeasonHistoryArgs) -> Result<(history::SeasonHistory, bool), Invalid> {
        let params = history::SeasonHistory {
            series_id: args.series_id,
            season_number: args.season_number,
            filter: history::HistoryFilter {
                event_type: args.event_type,
                include_series: args.include_series,
                include_episode: args.include_episode,
            },
        };
        Ok((params, args.verbose))
    }

    fn result(output: Vec<HistoryResource>, verbose: bool) -> Self::Result {
        Items::project(output, verbose)
    }
}

/// Arguments of `sonarr_list_episode_history`.
#[cfg(feature = "v5")]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EpisodeHistoryArgs {
    /// The episode's id.
    pub episode_id: EpisodeId,
    /// Only records of this event type.
    #[serde(default, deserialize_with = "input::option")]
    pub event_type: Option<EpisodeHistoryEventType>,
    /// Embed each record's series.
    #[serde(default)]
    pub include_series: Option<bool>,
    /// Embed each record's episode.
    #[serde(default)]
    pub include_episode: Option<bool>,
    /// Return whole records instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

#[cfg(feature = "v5")]
impl McpOperation for history::Episode {
    type Args = EpisodeHistoryArgs;
    type Shape = bool;
    type Result = Items<Projection<HistorySummary, HistoryResource>>;

    fn params(
        args: EpisodeHistoryArgs,
    ) -> Result<((EpisodeId, history::HistoryFilter), bool), Invalid> {
        let filter = history::HistoryFilter {
            event_type: args.event_type,
            include_series: args.include_series,
            include_episode: args.include_episode,
        };
        Ok(((args.episode_id, filter), args.verbose))
    }

    fn result(output: Vec<HistoryResource>, verbose: bool) -> Self::Result {
        Items::project(output, verbose)
    }
}

/// Arguments of `sonarr_get_statistics`; each `*_not` flag counts the series
/// outside its list instead.
#[cfg(feature = "v5")]
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StatisticsArgs {
    /// Only series under these root folder paths.
    #[serde(default)]
    pub root_folder_paths: Vec<String>,
    /// Count the series outside `root_folder_paths` instead.
    #[serde(default)]
    pub root_folder_paths_not: Option<bool>,
    /// Only series with these tags.
    #[serde(default)]
    pub tag_ids: Vec<TagId>,
    /// Count the series without the `tag_ids` tags instead.
    #[serde(default)]
    pub tag_ids_not: Option<bool>,
    /// Only series with these quality profiles.
    #[serde(default)]
    pub quality_profile_ids: Vec<QualityProfileId>,
    /// Count the series outside `quality_profile_ids` instead.
    #[serde(default)]
    pub quality_profile_ids_not: Option<bool>,
    /// Only monitored (`true`) or unmonitored (`false`) series.
    #[serde(default)]
    pub monitored: Option<bool>,
    /// Only series of these types.
    #[serde(default, deserialize_with = "input::list")]
    pub series_types: Vec<SeriesTypes>,
    /// Count the series not of the `series_types` types instead.
    #[serde(default)]
    pub series_types_not: Option<bool>,
}

#[cfg(feature = "v5")]
impl McpOperation for ops::statistics::Get {
    type Args = StatisticsArgs;
    type Shape = ();
    type Result = Record<StatisticsResource, StatisticsSummary>;

    fn params(args: StatisticsArgs) -> Result<(StatisticsQuery, ()), Invalid> {
        let query = StatisticsQuery {
            root_folder_paths: args.root_folder_paths,
            root_folder_paths_not: args.root_folder_paths_not,
            tag_ids: args.tag_ids,
            tag_ids_not: args.tag_ids_not,
            quality_profile_ids: args.quality_profile_ids,
            quality_profile_ids_not: args.quality_profile_ids_not,
            monitored: args.monitored,
            series_types: args.series_types,
            series_types_not: args.series_types_not,
        };
        Ok((query, ()))
    }

    fn result(output: StatisticsResource, (): ()) -> Self::Result {
        Record::new(output)
    }
}

/// Arguments of `sonarr_list_blocklist`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BlocklistListArgs {
    /// One-based page number.
    #[serde(default)]
    pub page: Page,
    /// Entries per page.
    #[serde(default)]
    pub page_size: PageSize,
    /// Sort key, such as `date`.
    #[serde(default)]
    pub sort_key: Option<String>,
    /// Sort direction.
    #[serde(default, deserialize_with = "input::option")]
    pub sort_direction: Option<SortDirection>,
    /// Only entries of these series.
    #[serde(default)]
    pub series_ids: Vec<SeriesId>,
    /// Only entries of these download protocols.
    #[serde(default, deserialize_with = "input::list")]
    pub protocols: Vec<DownloadProtocol>,
    /// Return whole entries instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

impl McpOperation for blocklist::List {
    type Args = BlocklistListArgs;
    type Shape = bool;
    type Result = Items<Projection<BlocklistSummary, BlocklistResource>>;

    fn params(args: BlocklistListArgs) -> Result<(ops::Page<BlocklistQuery>, bool), Invalid> {
        let page = ops::Page {
            paging: paging(
                args.page,
                args.page_size,
                args.sort_key,
                args.sort_direction,
            ),
            query: BlocklistQuery {
                series_ids: args.series_ids,
                protocols: args.protocols,
            },
        };
        Ok((page, args.verbose))
    }

    fn result(output: Self::Output, verbose: bool) -> Self::Result {
        Items::project(output.records.unwrap_or_default(), verbose).paged(
            output.page,
            output.page_size,
            output.total_records,
        )
    }
}

impl McpOperation for blocklist::Clear {
    type Args = crate::mcp::NoArgs;
    type Shape = ();
    type Result = Receipt;

    fn params(_args: Self::Args) -> Result<((), ()), Invalid> {
        Ok(((), ()))
    }

    fn result(cleared: usize, (): ()) -> Receipt {
        Receipt::count(cleared)
    }
}

/// Arguments of `sonarr_search_releases` and `sonarr_list_release_decisions`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReleaseSearchArgs {
    /// The series whose season to search for; needs `season_number`.
    #[serde(default)]
    pub series_id: Option<SeriesId>,
    /// The episode to search for; send it without `series_id` and
    /// `season_number`.
    #[serde(default)]
    pub episode_id: Option<EpisodeId>,
    /// The season to search for, 0 for specials; needs `series_id`.
    #[serde(default)]
    pub season_number: Option<i32>,
    /// Return whole releases instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

impl ReleaseSearchArgs {
    fn split(self) -> Result<(releases::ReleaseSearch, bool), Invalid> {
        let search = releases::ReleaseSearch::from_filters(
            self.series_id,
            self.episode_id,
            self.season_number,
        )?;
        Ok((search, self.verbose))
    }
}

impl McpOperation for releases::Search {
    type Args = ReleaseSearchArgs;
    type Shape = bool;
    type Result = Items<Projection<ReleaseSummary, ReleaseResource>>;

    fn params(args: ReleaseSearchArgs) -> Result<(releases::ReleaseSearch, bool), Invalid> {
        args.split()
    }

    fn result(output: Vec<ReleaseResource>, verbose: bool) -> Self::Result {
        Items::project(output, verbose)
    }
}

#[cfg(feature = "v5")]
impl McpOperation for releases::Decisions {
    type Args = ReleaseSearchArgs;
    type Shape = bool;
    type Result =
        Items<Projection<ReleaseDecisionSummary, sonarr_core::models::v5::ReleaseResource>>;

    fn params(args: ReleaseSearchArgs) -> Result<(releases::ReleaseSearch, bool), Invalid> {
        args.split()
    }

    fn result(output: Self::Output, verbose: bool) -> Self::Result {
        Items::project(output, verbose)
    }
}

/// Arguments of `sonarr_grab_release`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReleaseGrabArgs {
    /// The release's `guid`, from `sonarr_search_releases`.
    #[schemars(length(min = 1))]
    pub guid: String,
    /// The release's `indexerId`, from `sonarr_search_releases`.
    pub indexer_id: IndexerId,
}

impl McpOperation for releases::Grab {
    type Args = ReleaseGrabArgs;
    type Shape = ();
    type Result = Record<ReleaseResource, ReleaseSummary>;

    fn params(args: ReleaseGrabArgs) -> Result<((String, IndexerId), ()), Invalid> {
        Ok(((args.guid, args.indexer_id), ()))
    }

    fn result(output: ReleaseResource, (): ()) -> Self::Result {
        Record::new(output)
    }
}

/// Arguments of `sonarr_parse_title`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ParseArgs {
    /// The release title to parse; required even with `path`.
    #[schemars(length(min = 1))]
    pub title: String,
    /// A file path to parse instead of the title.
    #[serde(default)]
    pub path: Option<String>,
}

impl McpOperation for releases::Parse {
    type Args = ParseArgs;
    type Shape = ();
    type Result = Record<ParseResource, ParseSummary>;

    fn params(args: ParseArgs) -> Result<((String, Option<String>), ()), Invalid> {
        Ok(((args.title, args.path), ()))
    }

    fn result(output: ParseResource, (): ()) -> Self::Result {
        Record::new(output)
    }
}

/// Arguments of `sonarr_list_manual_import`; each filter is sent only when
/// set.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ManualImportListArgs {
    /// A folder to scan for importable files.
    #[serde(default)]
    pub folder: Option<String>,
    /// A download-client download id to scope the candidates to.
    #[serde(default)]
    pub download_id: Option<String>,
    /// A series to scope the candidates to; Sonarr then ignores `folder` and
    /// `download_id`.
    #[serde(default)]
    pub series_id: Option<SeriesId>,
    /// A season of the series; 0 is specials.
    #[serde(default)]
    pub season_number: Option<i32>,
    /// Leave out files already imported; Sonarr's default is `true`.
    #[serde(default)]
    pub filter_existing_files: Option<bool>,
    /// Return whole candidates instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

impl McpOperation for manual_import::List {
    type Args = ManualImportListArgs;
    type Shape = bool;
    type Result = Items<Projection<ManualImportSummary, ManualImportResource>>;

    fn params(args: ManualImportListArgs) -> Result<(ManualImportQuery, bool), Invalid> {
        let query = ManualImportQuery {
            folder: args.folder,
            download_id: args.download_id,
            series_id: args.series_id,
            season_number: args.season_number,
            filter_existing_files: args.filter_existing_files,
        };
        Ok((query, args.verbose))
    }

    fn result(output: Vec<ManualImportResource>, verbose: bool) -> Self::Result {
        Items::project(output, verbose)
    }
}

/// Arguments of `sonarr_reprocess_manual_import`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReprocessArgs {
    /// Candidates from `sonarr_list_manual_import` or an earlier reprocess,
    /// with `seriesId`, `episodeIds`, quality, languages or release group
    /// edited.
    #[schemars(length(min = 1))]
    pub files: Vec<Value>,
}

impl McpOperation for manual_import::Reprocess {
    type Args = ReprocessArgs;
    type Shape = ();
    type Result = Items<Record<ManualImportReprocessResource, ManualImportSummary>>;

    fn params(args: ReprocessArgs) -> Result<(Vec<ManualImportReprocessResource>, ()), Invalid> {
        let files = ids("files", args.files)?;
        Ok((
            decode(Value::Array(files), "files", "manual-import item")?,
            (),
        ))
    }

    fn result(output: Vec<ManualImportReprocessResource>, (): ()) -> Self::Result {
        output
            .into_iter()
            .map(Record::new)
            .collect::<Vec<_>>()
            .into()
    }
}

/// Arguments of `sonarr_commit_manual_import`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommitArgs {
    /// Candidates from `sonarr_list_manual_import` or
    /// `sonarr_reprocess_manual_import`. Each needs a `path`, a series
    /// (`seriesId`, else `series.id`) and episodes (`episodeIds`, else the
    /// ids of `episodes`).
    #[schemars(length(min = 1))]
    pub files: Vec<Value>,
    /// `move` relocates the files, `copy` copies or hardlinks them, and
    /// `auto` copies files a client still seeds and moves the rest.
    #[serde(deserialize_with = "input::value")]
    pub import_mode: ImportMode,
}

impl McpOperation for manual_import::Commit {
    type Args = CommitArgs;
    type Shape = ();
    type Result = Record<CommandResource, CommandSummary>;

    fn params(args: CommitArgs) -> Result<((Vec<ManualImportFile>, ImportMode), ()), Invalid> {
        Ok(((manual_import_files(args.files)?, args.import_mode), ()))
    }

    fn result(output: CommandResource, (): ()) -> Self::Result {
        Record::new(output)
    }
}
