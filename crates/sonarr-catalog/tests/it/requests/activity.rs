use serde_json::json;
use sonarr_catalog::ops::history::{HistoryFilter, SeriesHistory};
use sonarr_catalog::ops::queue::Removal;
use sonarr_catalog::ops::releases::ReleaseSearch;
use sonarr_catalog::ops::{
    Page, blocklist, commands, history, manual_import, queue, releases, wanted,
};
use sonarr_core::client::{
    BlocklistQuery, HistoryQuery, ManualImportQuery, QueueQuery, WantedCutoffQuery,
    WantedMissingQuery,
};
use sonarr_core::models::{
    Blocklist, DownloadProtocol, EpisodeHistoryEventType, ImportMode, ManualImportFile,
    QueueStatus, RemoveFromClient, SkipRedownload,
};
use sonarr_core::requests::CommandRequest;

use super::harness::{Expect, Row, delete, from_json, get, id, post, row};
use super::system::{PAGING, paging};
use crate::common::fixture;

/// `PAGING` followed by `pairs`.
fn paged(pairs: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    [PAGING.as_slice(), pairs].concat()
}

/// A command started with `body`, the way every trigger is sent.
fn command(body: serde_json::Value) -> [Expect; 1] {
    [post("/api/v3/command")
        .json(body)
        .reply(fixture("v3", "command_queued"))]
}

const REMOVAL: Removal = Removal {
    remove_from_client: Some(RemoveFromClient::Yes),
    blocklist: Blocklist::No,
    skip_redownload: SkipRedownload::Yes,
    change_category: Some(false),
};

const REMOVAL_QUERY: [(&str, &str); 4] = [
    ("removeFromClient", "true"),
    ("blocklist", "false"),
    ("skipRedownload", "true"),
    ("changeCategory", "false"),
];

#[expect(
    clippy::unwrap_used,
    clippy::too_many_lines,
    reason = "the sample parameters are valid literals, one row per operation"
)]
pub(crate) fn rows() -> Vec<Row> {
    let manual_file = json!({"path": "/downloads/a.mkv", "seriesId": 7, "episodeIds": [10]});
    vec![
        row::<wanted::Missing>(
            Page {
                paging: paging(),
                query: WantedMissingQuery {
                    monitored: Some(true),
                    include_series: Some(false),
                    include_images: Some(true),
                },
            },
            [get("/api/v3/wanted/missing").query(&paged(&[
                ("includeSeries", "false"),
                ("includeImages", "true"),
                ("monitored", "true"),
            ]))],
        ),
        row::<wanted::Cutoff>(
            Page {
                paging: paging(),
                query: WantedCutoffQuery {
                    monitored: Some(false),
                    include_series: Some(true),
                    include_episode_file: Some(true),
                    include_images: Some(false),
                },
            },
            [get("/api/v3/wanted/cutoff").query(&paged(&[
                ("includeSeries", "true"),
                ("includeEpisodeFile", "true"),
                ("includeImages", "false"),
                ("monitored", "false"),
            ]))],
        ),
        row::<queue::List>(
            Page {
                paging: paging(),
                query: QueueQuery {
                    series_ids: vec![id(7), id(8)],
                    include_unknown_series_items: Some(true),
                    include_series: Some(false),
                    include_episode: Some(true),
                    protocol: Some(DownloadProtocol::Torrent),
                    languages: vec![1, 2],
                    quality: vec![4],
                    status: vec![QueueStatus::Paused],
                },
            },
            [get("/api/v3/queue").query(&paged(&[
                ("includeUnknownSeriesItems", "true"),
                ("includeSeries", "false"),
                ("includeEpisode", "true"),
                ("seriesIds", "7"),
                ("seriesIds", "8"),
                ("protocol", "torrent"),
                ("languages", "1"),
                ("languages", "2"),
                ("quality", "4"),
                ("status", "paused"),
            ]))],
        ),
        row::<queue::Status>((), [get("/api/v3/queue/status")]),
        row::<queue::Get>(
            id(31),
            [
                get("/api/v3/queue/status").reply(json!({"totalCount": 2})),
                get("/api/v3/queue")
                    .query(&[
                        ("page", "1"),
                        ("pageSize", "2"),
                        ("includeSeries", "true"),
                        ("includeEpisode", "true"),
                    ])
                    .reply(json!({"records": [{"id": 31}]})),
            ],
        ),
        row::<queue::Grab>(
            id(31),
            [post("/api/v3/queue/grab/{id}")
                .at("/api/v3/queue/grab/31")
                .empty()],
        ),
        row::<queue::BulkGrab>(
            vec![id(31), id(32)],
            [post("/api/v3/queue/grab/bulk")
                .json(json!({"ids": [31, 32]}))
                .empty()],
        ),
        row::<queue::Remove>(
            (id(31), REMOVAL),
            [delete("/api/v3/queue/{id}")
                .at("/api/v3/queue/31")
                .query(&REMOVAL_QUERY)],
        ),
        row::<queue::BulkRemove>(
            (vec![id(31), id(32)], REMOVAL),
            [delete("/api/v3/queue/bulk")
                .query(&REMOVAL_QUERY)
                .json(json!({"ids": [31, 32]}))],
        ),
        row::<history::List>(
            Page {
                paging: paging(),
                query: HistoryQuery {
                    series_ids: vec![id(7)],
                    episode_id: Some(id(10)),
                    include_series: Some(true),
                    include_episode: Some(false),
                    event_types: vec![
                        EpisodeHistoryEventType::Grabbed,
                        EpisodeHistoryEventType::DownloadFailed,
                    ],
                    download_id: Some("abc".to_owned()),
                    languages: vec![1],
                    quality: vec![4, 5],
                },
            },
            [get("/api/v3/history").query(&paged(&[
                ("includeSeries", "true"),
                ("includeEpisode", "false"),
                ("eventType", "1"),
                ("eventType", "4"),
                ("episodeId", "10"),
                ("downloadId", "abc"),
                ("seriesIds", "7"),
                ("languages", "1"),
                ("quality", "4"),
                ("quality", "5"),
            ]))],
        ),
        row::<history::Series>(
            SeriesHistory {
                series_id: id(7),
                season_number: Some(2),
                filter: HistoryFilter {
                    event_type: Some(EpisodeHistoryEventType::Grabbed),
                    include_series: Some(false),
                    include_episode: Some(true),
                },
            },
            [get("/api/v3/history/series")
                .query(&[
                    ("seriesId", "7"),
                    ("seasonNumber", "2"),
                    ("eventType", "grabbed"),
                    ("includeSeries", "false"),
                    ("includeEpisode", "true"),
                ])
                .list()],
        ),
        row::<history::Retry>(
            id(40),
            [post("/api/v3/history/failed/{id}")
                .at("/api/v3/history/failed/40")
                .empty()],
        ),
        row::<blocklist::List>(
            Page {
                paging: paging(),
                query: BlocklistQuery {
                    series_ids: vec![id(7), id(8)],
                    protocols: vec![DownloadProtocol::Usenet],
                },
            },
            [get("/api/v3/blocklist").query(&paged(&[
                ("seriesIds", "7"),
                ("seriesIds", "8"),
                ("protocols", "usenet"),
            ]))],
        ),
        row::<blocklist::Remove>(
            id(50),
            [delete("/api/v3/blocklist/{id}").at("/api/v3/blocklist/50")],
        ),
        row::<blocklist::Clear>(
            (),
            [
                get("/api/v3/blocklist")
                    .query(&[("page", "1"), ("pageSize", "250")])
                    .reply(json!({"records": [{"id": 50}, {"id": 51}], "totalRecords": 2})),
                delete("/api/v3/blocklist/bulk").json(json!({"ids": [50, 51]})),
            ],
        ),
        row::<commands::List>((), [get("/api/v3/command").list()]),
        row::<commands::Get>(
            id(60),
            [get("/api/v3/command/{id}").at("/api/v3/command/60")],
        ),
        row::<commands::Cancel>(
            id(60),
            [delete("/api/v3/command/{id}").at("/api/v3/command/60")],
        ),
        row::<commands::SeriesSearch>(
            id(7),
            command(json!({"name": "SeriesSearch", "seriesId": 7})),
        ),
        row::<commands::EpisodeSearch>(
            vec![id(10), id(11)],
            command(json!({"name": "EpisodeSearch", "episodeIds": [10, 11]})),
        ),
        row::<commands::SeasonSearch>(
            (id(7), 2),
            command(json!({"name": "SeasonSearch", "seriesId": 7, "seasonNumber": 2})),
        ),
        row::<commands::MissingSearch>((), command(json!({"name": "MissingEpisodeSearch"}))),
        row::<commands::CutoffSearch>((), command(json!({"name": "CutoffUnmetEpisodeSearch"}))),
        row::<commands::Refresh>(
            Some(id(7)),
            command(json!({"name": "RefreshSeries", "seriesId": 7})),
        ),
        row::<commands::Rescan>(None, command(json!({"name": "RescanSeries"}))),
        row::<commands::RssSync>((), command(json!({"name": "RssSync"}))),
        row::<commands::Rename>(
            id(7),
            command(json!({"name": "RenameSeries", "seriesIds": [7]})),
        ),
        row::<commands::Run>(
            CommandRequest::new(
                "RefreshMonitoredDownloads",
                json!({"sendUpdates": true}).as_object().cloned(),
            )
            .unwrap(),
            command(json!({"name": "RefreshMonitoredDownloads", "sendUpdates": true})),
        ),
        row::<releases::Search>(
            ReleaseSearch {
                series_id: id(7),
                episode_id: Some(id(10)),
                season_number: Some(2),
            },
            [get("/api/v3/release")
                .query(&[
                    ("seriesId", "7"),
                    ("episodeId", "10"),
                    ("seasonNumber", "2"),
                ])
                .list()],
        ),
        row::<releases::Grab>(
            ("guid-1".to_owned(), id(21)),
            [post("/api/v3/release").json(json!({"guid": "guid-1", "indexerId": 21}))],
        ),
        row::<releases::Parse>(
            (
                "Show.S01E01.1080p".to_owned(),
                Some("/downloads/a.mkv".to_owned()),
            ),
            [get("/api/v3/parse")
                .query(&[("title", "Show.S01E01.1080p"), ("path", "/downloads/a.mkv")])],
        ),
        row::<manual_import::List>(
            ManualImportQuery {
                folder: Some("/downloads".to_owned()),
                download_id: Some("abc".to_owned()),
                series_id: Some(id(7)),
                season_number: Some(1),
                filter_existing_files: Some(false),
            },
            [get("/api/v3/manualimport")
                .query(&[
                    ("folder", "/downloads"),
                    ("downloadId", "abc"),
                    ("seriesId", "7"),
                    ("seasonNumber", "1"),
                    ("filterExistingFiles", "false"),
                ])
                .list()],
        ),
        row::<manual_import::Reprocess>(
            vec![from_json(
                &json!({"id": 1, "path": "/downloads/a.mkv", "seriesId": 7}),
            )],
            [post("/api/v3/manualimport")
                .json(json!([{"id": 1, "path": "/downloads/a.mkv", "seriesId": 7}]))
                .list()],
        ),
        row::<manual_import::Commit>(
            (
                vec![ManualImportFile {
                    path: Some("/downloads/a.mkv".to_owned()),
                    series_id: Some(id(7)),
                    episode_ids: Some(vec![id(10)]),
                    ..ManualImportFile::default()
                }],
                ImportMode::Copy,
            ),
            command(json!({
                "name": "ManualImport",
                "files": [manual_file],
                "importMode": "copy",
            })),
        ),
    ]
}

#[cfg(feature = "v5")]
#[expect(clippy::too_many_lines, reason = "one row per operation")]
pub(crate) fn v5_rows() -> Vec<Row> {
    use sonarr_catalog::ops::history::SeasonHistory;
    use sonarr_catalog::ops::statistics;
    use sonarr_core::client::StatisticsQuery;
    use sonarr_core::models::SeriesTypes;

    use super::harness::detect_v5;

    vec![
        row::<history::Season>(
            SeasonHistory {
                series_id: id(7),
                season_number: 0,
                filter: HistoryFilter {
                    event_type: Some(EpisodeHistoryEventType::DownloadFailed),
                    include_series: Some(true),
                    include_episode: Some(true),
                },
            },
            [
                detect_v5(),
                get("/api/v5/history/season")
                    .query(&[
                        ("seriesId", "7"),
                        ("seasonNumber", "0"),
                        ("eventType", "downloadFailed"),
                        ("includeSubresources", "series"),
                        ("includeSubresources", "episode"),
                    ])
                    .reply(json!([fixture("v5", "history_record")])),
            ],
        ),
        row::<history::Episode>(
            (
                id(10),
                HistoryFilter {
                    event_type: None,
                    include_series: None,
                    include_episode: Some(true),
                },
            ),
            [
                detect_v5(),
                get("/api/v5/history/episode")
                    .query(&[("episodeId", "10"), ("includeSubresources", "episode")])
                    .reply(json!([fixture("v5", "history_record")])),
            ],
        ),
        row::<statistics::Get>(
            StatisticsQuery {
                root_folder_paths: vec!["/tv".to_owned(), "/anime".to_owned()],
                root_folder_paths_not: Some(true),
                tag_ids: vec![id(3)],
                tag_ids_not: Some(false),
                quality_profile_ids: vec![id(4)],
                quality_profile_ids_not: Some(true),
                monitored: Some(true),
                series_types: vec![SeriesTypes::Daily],
                series_types_not: Some(false),
            },
            [
                detect_v5(),
                get("/api/v5/statistics")
                    .query(&[
                        ("rootFolderPaths", "/tv"),
                        ("rootFolderPaths", "/anime"),
                        ("rootFolderPathsNot", "true"),
                        ("tagIds", "3"),
                        ("tagIdsNot", "false"),
                        ("qualityProfileIds", "4"),
                        ("qualityProfileIdsNot", "true"),
                        ("monitored", "true"),
                        ("seriesTypes", "daily"),
                        ("seriesTypesNot", "false"),
                    ])
                    .reply(fixture("v5", "statistics")),
            ],
        ),
        row::<releases::Decisions>(
            ReleaseSearch {
                series_id: id(7),
                episode_id: None,
                season_number: Some(1),
            },
            [
                detect_v5(),
                get("/api/v5/release")
                    .query(&[("seriesId", "7"), ("seasonNumber", "1")])
                    .list(),
            ],
        ),
    ]
}
