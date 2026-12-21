use serde_json::json;
use sonarr_catalog::ops::{blocklist, history, manual_import, queue, releases, wanted};
use sonarr_core::Method;

use super::{check, page, refuses};

#[tokio::test]
async fn wanted_lists_send_their_paging_and_filters() {
    let episodes = page(&json!([{"id": 4, "title": "Pilot", "overview": "x"}]));
    let paged = json!({"items": [{"id": 4, "title": "Pilot"}], "count": 1, "page": 2, "page_size": 10, "total_records": 11});
    check::<wanted::Missing>(
        json!({"page": 2, "page_size": 10, "sort_key": "airDateUtc", "sort_direction": "desc",
               "monitored": true, "include_series": false, "include_images": true}),
        &[(Method::GET, "/api/v3/wanted/missing", episodes.clone())],
        &["GET /api/v3/wanted/missing?page=2&pageSize=10&sortKey=airDateUtc&sortDirection=descending&includeSeries=false&includeImages=true&monitored=true"],
        paged.clone(),
    )
    .await;
    check::<wanted::Cutoff>(
        json!({"page": 2, "page_size": 10, "sort_key": "airDateUtc", "sort_direction": "asc",
               "monitored": false, "include_episode_file": true, "include_images": false}),
        &[(Method::GET, "/api/v3/wanted/cutoff", episodes)],
        &["GET /api/v3/wanted/cutoff?page=2&pageSize=10&sortKey=airDateUtc&sortDirection=ascending&includeSeries=true&includeEpisodeFile=true&includeImages=false&monitored=false"],
        paged,
    )
    .await;
}

#[tokio::test]
async fn queue_tools_send_their_filters_and_removals() {
    check::<queue::List>(
        json!({"series_ids": [7], "status": ["delay"], "protocol": "torrent", "languages": [1],
               "quality": [2], "include_unknown_series_items": true, "include_episode": false, "verbose": true}),
        &[(Method::GET, "/api/v3/queue", page(&json!([{"id": 3, "trackedDownloadState": "importPending"}])))],
        &["GET /api/v3/queue?page=1&pageSize=25&includeUnknownSeriesItems=true&includeSeries=true&includeEpisode=false&seriesIds=7&protocol=torrent&languages=1&quality=2&status=delay"],
        json!({"items": [{"id": 3, "trackedDownloadState": "importPending"}], "count": 1, "page": 2, "page_size": 10, "total_records": 11}),
    )
    .await;
    check::<queue::BulkGrab>(
        json!({"ids": [3, 4]}),
        &[(Method::POST, "/api/v3/queue/grab/bulk", json!({}))],
        &[r#"POST /api/v3/queue/grab/bulk {"ids":[3,4]}"#],
        json!({"ids": [3, 4], "count": 2}),
    )
    .await;
    refuses::<queue::BulkGrab>(json!({"ids": []}), "ids must contain at least one id").await;
    check::<queue::Remove>(
        json!({"id": 3, "remove_from_client": false, "blocklist": true, "skip_redownload": true, "change_category": true}),
        &[(Method::DELETE, "/api/v3/queue/{id}", json!({}))],
        &["DELETE /api/v3/queue/3?removeFromClient=false&blocklist=true&skipRedownload=true&changeCategory=true"],
        json!({"ids": [3], "count": 1}),
    )
    .await;
    check::<queue::Remove>(
        json!({"id": 3}),
        &[(Method::DELETE, "/api/v3/queue/{id}", json!({}))],
        &["DELETE /api/v3/queue/3?blocklist=false&skipRedownload=false"],
        json!({"ids": [3], "count": 1}),
    )
    .await;
    check::<queue::BulkRemove>(
        json!({"ids": [3, 4], "blocklist": true}),
        &[(Method::DELETE, "/api/v3/queue/bulk", json!({}))],
        &[r#"DELETE /api/v3/queue/bulk?blocklist=true&skipRedownload=false {"ids":[3,4]}"#],
        json!({"ids": [3, 4], "count": 2}),
    )
    .await;
    check::<queue::BulkRemove>(
        json!({"ids": [3, 4], "remove_from_client": true, "blocklist": true, "change_category": false}),
        &[(Method::DELETE, "/api/v3/queue/bulk", json!({}))],
        &[r#"DELETE /api/v3/queue/bulk?removeFromClient=true&blocklist=true&skipRedownload=false&changeCategory=false {"ids":[3,4]}"#],
        json!({"ids": [3, 4], "count": 2}),
    )
    .await;
    refuses::<queue::BulkRemove>(json!({"ids": []}), "ids must contain at least one id").await;
}

#[tokio::test]
async fn history_tools_send_their_filters() {
    check::<history::List>(
        json!({"series_ids": [7], "episode_id": 4, "event_types": ["grabbed"], "download_id": "abc",
               "languages": [1], "quality": [2], "include_series": false}),
        &[(Method::GET, "/api/v3/history", page(&json!([{"id": 5, "eventType": "grabbed", "data": {}}])))],
        &["GET /api/v3/history?page=1&pageSize=25&includeSeries=false&includeEpisode=true&eventType=1&episodeId=4&downloadId=abc&seriesIds=7&languages=1&quality=2"],
        json!({"items": [{"id": 5, "eventType": "grabbed"}], "count": 1, "page": 2, "page_size": 10, "total_records": 11}),
    )
    .await;
    check::<history::Series>(
        json!({"series_id": 7, "season_number": 1, "event_type": "grabbed", "include_series": true, "include_episode": false, "verbose": true}),
        &[(Method::GET, "/api/v3/history/series", json!([{"id": 5, "data": {}}]))],
        &["GET /api/v3/history/series?seriesId=7&seasonNumber=1&eventType=grabbed&includeSeries=true&includeEpisode=false"],
        json!({"items": [{"id": 5, "data": {}}], "count": 1}),
    )
    .await;
}

#[cfg(feature = "v5")]
#[tokio::test]
async fn v5_history_and_statistics_send_their_filters() {
    let v5 = || {
        (
            Method::GET,
            "/api",
            crate::common::fixture("v3", "api_info_v5_current"),
        )
    };
    check::<history::Season>(
        json!({"series_id": 7, "season_number": 1, "event_type": "grabbed", "include_series": true}),
        &[v5(), (Method::GET, "/api/v5/history/season", json!([{"id": 5, "sourceTitle": "Show.S01", "quality": {}, "languages": [], "customFormats": [], "data": {}}]))],
        &["GET /api", "GET /api/v5/history/season?seriesId=7&seasonNumber=1&eventType=grabbed&includeSubresources=series"],
        json!({"items": [{"id": 5, "sourceTitle": "Show.S01"}], "count": 1}),
    )
    .await;
    check::<history::Episode>(
        json!({"episode_id": 4, "include_episode": true}),
        &[v5(), (Method::GET, "/api/v5/history/episode", json!([]))],
        &[
            "GET /api",
            "GET /api/v5/history/episode?episodeId=4&includeSubresources=episode",
        ],
        json!({"items": [], "count": 0}),
    )
    .await;
    check::<sonarr_catalog::ops::statistics::Get>(
        json!({"root_folder_paths": ["/tv"], "root_folder_paths_not": true, "tag_ids": [3], "tag_ids_not": false,
               "quality_profile_ids": [4], "quality_profile_ids_not": true, "monitored": true,
               "series_types": ["anime"], "series_types_not": false}),
        &[v5(), (Method::GET, "/api/v5/statistics", json!({"seriesCount": 2, "qualityProfileStatistics": [], "qualityStatistics": [], "tagStatistics": []}))],
        &["GET /api", "GET /api/v5/statistics?rootFolderPaths=/tv&rootFolderPathsNot=true&tagIds=3&tagIdsNot=false&qualityProfileIds=4&qualityProfileIdsNot=true&monitored=true&seriesTypes=anime&seriesTypesNot=false"],
        json!({"seriesCount": 2, "qualityProfileStatistics": [], "qualityStatistics": [], "tagStatistics": []}),
    )
    .await;
    check::<releases::Decisions>(
        json!({"series_id": 7, "episode_id": 4, "season_number": 1}),
        &[
            v5(),
            (
                Method::GET,
                "/api/v5/release",
                json!([{"release": {"guid": "g"}, "qualityWeight": 3}]),
            ),
        ],
        &[
            "GET /api",
            "GET /api/v5/release?seriesId=7&episodeId=4&seasonNumber=1",
        ],
        json!({"items": [{"release": {"guid": "g"}}], "count": 1}),
    )
    .await;
}

#[tokio::test]
async fn blocklist_tools_send_their_filters() {
    check::<blocklist::List>(
        json!({"series_ids": [7], "protocols": ["usenet"], "sort_key": "date"}),
        &[(
            Method::GET,
            "/api/v3/blocklist",
            page(&json!([{"id": 2, "message": "x"}])),
        )],
        &["GET /api/v3/blocklist?page=1&pageSize=25&sortKey=date&seriesIds=7&protocols=usenet"],
        json!({"items": [{"id": 2}], "count": 1, "page": 2, "page_size": 10, "total_records": 11}),
    )
    .await;
    check::<blocklist::Clear>(
        json!({}),
        &[
            (
                Method::GET,
                "/api/v3/blocklist",
                page(&json!([{"id": 2}, {"id": 3}])),
            ),
            (Method::DELETE, "/api/v3/blocklist/bulk", json!({})),
        ],
        &[
            "GET /api/v3/blocklist?page=1&pageSize=250",
            r#"DELETE /api/v3/blocklist/bulk {"ids":[2,3]}"#,
        ],
        json!({"count": 2}),
    )
    .await;
}

#[tokio::test]
async fn release_tools_send_their_search_and_grab() {
    check::<releases::Search>(
        json!({"series_id": 7, "episode_id": 4, "season_number": 1, "verbose": true}),
        &[(
            Method::GET,
            "/api/v3/release",
            json!([{"guid": "g", "rejections": []}]),
        )],
        &["GET /api/v3/release?seriesId=7&episodeId=4&seasonNumber=1"],
        json!({"items": [{"guid": "g", "rejections": []}], "count": 1}),
    )
    .await;
    check::<releases::Grab>(
        json!({"guid": "g", "indexer_id": 2}),
        &[(
            Method::POST,
            "/api/v3/release",
            json!({"guid": "g", "rejections": []}),
        )],
        &[r#"POST /api/v3/release {"guid":"g","indexerId":2}"#],
        json!({"guid": "g", "rejections": []}),
    )
    .await;
    check::<releases::Parse>(
        json!({"title": "Show.S01E01", "path": "/x"}),
        &[(
            Method::GET,
            "/api/v3/parse",
            json!({"title": "Show.S01E01"}),
        )],
        &["GET /api/v3/parse?title=Show.S01E01&path=/x"],
        json!({"title": "Show.S01E01"}),
    )
    .await;
}

#[tokio::test]
async fn manual_import_tools_send_their_items() {
    check::<manual_import::List>(
        json!({"folder": "/dl", "download_id": "abc", "series_id": 7, "season_number": 1, "filter_existing_files": false}),
        &[(Method::GET, "/api/v3/manualimport", json!([{"id": 1, "path": "/dl/a.mkv", "name": "a"}]))],
        &["GET /api/v3/manualimport?folder=/dl&downloadId=abc&seriesId=7&seasonNumber=1&filterExistingFiles=false"],
        json!({"items": [{"id": 1, "path": "/dl/a.mkv"}], "count": 1}),
    )
    .await;
    check::<manual_import::Reprocess>(
        json!({"files": [{"path": "/dl/a.mkv", "seriesId": 7}]}),
        &[(
            Method::POST,
            "/api/v3/manualimport",
            json!([{"path": "/dl/a.mkv", "seriesId": 7}]),
        )],
        &[r#"POST /api/v3/manualimport [{"path":"/dl/a.mkv","seriesId":7}]"#],
        json!({"items": [{"path": "/dl/a.mkv", "seriesId": 7}], "count": 1}),
    )
    .await;
    refuses::<manual_import::Reprocess>(json!({"files": []}), "files must contain at least one id")
        .await;
    refuses::<manual_import::Reprocess>(
        json!({"files": [{"path": 1}]}),
        "files: not a valid manual-import item at [0].path",
    )
    .await;
    check::<manual_import::Commit>(
        json!({"files": [{"path": "/dl/a.mkv", "seriesId": 7, "episodeIds": [4]}], "import_mode": "move"}),
        &[(Method::POST, "/api/v3/command", json!({"id": 30, "name": "ManualImport", "body": {}}))],
        &[r#"POST /api/v3/command {"files":[{"episodeIds":[4],"path":"/dl/a.mkv","seriesId":7}],"importMode":"move","name":"ManualImport"}"#],
        json!({"id": 30, "name": "ManualImport", "body": {}}),
    )
    .await;
}
