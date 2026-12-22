use serde_json::json;
use sonarr_catalog::ops::{calendar, episode_files, episodes, series};
use sonarr_core::client::{CalendarQuery, EpisodeFileQuery, EpisodeQuery};
use sonarr_core::models::{
    AddImportListExclusion, ApplyTags, DeleteFiles, EpisodeFileResource, MonitorTypes,
    MonitoringOptions, SeasonPassResource, SeasonPassSeriesResource, SeasonResource, SeriesTypes,
};
use sonarr_core::requests::{
    Ids, SeasonPass, SeriesBulkDelete, SeriesBulkEdit, SeriesEdits, TagEdit,
};

use super::harness::{Row, delete, from_json, get, id, post, put, row};

#[expect(
    clippy::unwrap_used,
    clippy::too_many_lines,
    reason = "the sample parameters are valid literals, one row per operation"
)]
pub(crate) fn rows() -> Vec<Row> {
    vec![
        row::<calendar::List>(
            CalendarQuery {
                start: Some("2026-01-02T03:04:05Z".parse().unwrap()),
                end: Some("2026-02-03T04:05:06Z".parse().unwrap()),
                unmonitored: Some(true),
                include_series: Some(false),
                include_episode_file: Some(true),
                include_episode_images: Some(false),
                tags: vec!["anime".to_owned(), "4k".to_owned()],
            },
            [get("/api/v3/calendar")
                .query(&[
                    ("start", "2026-01-02T03:04:05+00:00"),
                    ("end", "2026-02-03T04:05:06+00:00"),
                    ("unmonitored", "true"),
                    ("includeSeries", "false"),
                    ("includeEpisodeFile", "true"),
                    ("includeEpisodeImages", "false"),
                    ("tags", "anime,4k"),
                ])
                .list()],
        ),
        row::<series::List>(
            series::ListParams {
                tvdb_id: Some(81189),
                include_season_images: Some(true),
            },
            [get("/api/v3/series")
                .query(&[("tvdbId", "81189"), ("includeSeasonImages", "true")])
                .list()],
        ),
        row::<series::ListPage>(
            series::ListPageParams {
                list: series::ListParams {
                    tvdb_id: Some(81189),
                    include_season_images: Some(true),
                },
                range: 0..25,
            },
            [get("/api/v3/series")
                .query(&[("tvdbId", "81189"), ("includeSeasonImages", "true")])
                .list()],
        ),
        row::<series::Get>(
            series::GetParams {
                id: id(7),
                include_season_images: Some(false),
            },
            [get("/api/v3/series/{id}")
                .at("/api/v3/series/7")
                .query(&[("includeSeasonImages", "false")])],
        ),
        row::<series::Lookup>(
            "the wire".to_owned(),
            [get("/api/v3/series/lookup")
                .query(&[("term", "the wire")])
                .list()],
        ),
        row::<series::Add>(
            series::AddParams {
                lookup: series::AddLookup::Tvdb(id(79126)),
                quality_profile_id: id(4),
                root_folder: "/tv".to_owned(),
                language_profile_id: Some(id(1)),
                monitored: true,
            },
            [
                get("/api/v3/series/lookup")
                    .query(&[("term", "tvdb:79126")])
                    .reply(json!([
                        {"title": "Other", "tvdbId": 79127},
                        {"title": "The Wire", "tvdbId": 79126}
                    ])),
                post("/api/v3/series").json(json!({
                    "title": "The Wire",
                    "tvdbId": 79126,
                    "qualityProfileId": 4,
                    "languageProfileId": 1,
                    "rootFolderPath": "/tv",
                    "monitored": true,
                })),
            ],
        ),
        row::<series::Update>(
            series::UpdateParams {
                id: id(7),
                series: from_json(&json!({"id": 7, "title": "Severance"})),
                move_files: true,
            },
            [put("/api/v3/series/{id}")
                .at("/api/v3/series/7")
                .query(&[("moveFiles", "true")])
                .json(json!({"id": 7, "title": "Severance"}))],
        ),
        row::<series::SetMonitored>(
            (id(7), false),
            [
                get("/api/v3/series/{id}")
                    .at("/api/v3/series/7")
                    .reply(json!({"id": 7, "title": "Severance", "monitored": true})),
                put("/api/v3/series/{id}")
                    .at("/api/v3/series/7")
                    .json(json!({"id": 7, "title": "Severance", "monitored": false})),
            ],
        ),
        row::<series::SeasonPass>(
            SeasonPass::new(SeasonPassResource {
                series: Some(vec![SeasonPassSeriesResource {
                    id: Some(id(7)),
                    monitored: Some(true),
                    seasons: Some(vec![SeasonResource {
                        season_number: Some(2),
                        monitored: Some(false),
                        ..SeasonResource::default()
                    }]),
                    ..SeasonPassSeriesResource::default()
                }]),
                monitoring_options: Some(MonitoringOptions {
                    monitor: Some(MonitorTypes::Future),
                    ignore_episodes_with_files: Some(true),
                    ..MonitoringOptions::default()
                }),
                ..SeasonPassResource::default()
            })
            .unwrap(),
            [post("/api/v3/seasonpass")
                .json(json!({
                    "series": [{
                        "id": 7,
                        "monitored": true,
                        "seasons": [{"seasonNumber": 2, "monitored": false}],
                    }],
                    "monitoringOptions": {"monitor": "future", "ignoreEpisodesWithFiles": true},
                }))
                .empty()],
        ),
        row::<series::Delete>(
            series::DeleteParams {
                id: id(7),
                delete_files: DeleteFiles::Yes,
                add_import_list_exclusion: AddImportListExclusion::Yes,
            },
            [delete("/api/v3/series/{id}")
                .at("/api/v3/series/7")
                .query(&[("deleteFiles", "true"), ("addImportListExclusion", "true")])],
        ),
        row::<series::BulkEdit>(
            SeriesBulkEdit::new(
                Ids::new("ids", vec![id(7), id(8)]).unwrap(),
                TagEdit::new(Some(vec![id(3)]), Some(ApplyTags::Add)).unwrap(),
                SeriesEdits {
                    monitored: Some(true),
                    quality_profile_id: Some(id(4)),
                    series_type: Some(SeriesTypes::Anime),
                    season_folder: Some(false),
                    root_folder_path: Some("/tv".to_owned()),
                    move_files: true,
                    ..SeriesEdits::default()
                },
            )
            .unwrap(),
            [put("/api/v3/series/editor")
                .json(json!({
                    "seriesIds": [7, 8],
                    "monitored": true,
                    "qualityProfileId": 4,
                    "seriesType": "anime",
                    "seasonFolder": false,
                    "rootFolderPath": "/tv",
                    "moveFiles": true,
                    "tags": [3],
                    "applyTags": "add",
                }))
                .list()],
        ),
        row::<series::BulkDelete>(
            SeriesBulkDelete::new(
                Ids::new("ids", vec![id(7), id(8)]).unwrap(),
                DeleteFiles::Yes,
                AddImportListExclusion::No,
            ),
            [delete("/api/v3/series/editor")
                .json(json!({"seriesIds": [7, 8], "deleteFiles": true}))],
        ),
        row::<series::RenamePreview>(
            (id(7), Some(2)),
            [get("/api/v3/rename")
                .query(&[("seriesId", "7"), ("seasonNumber", "2")])
                .list()],
        ),
        row::<episodes::List>(
            EpisodeQuery {
                series_id: Some(id(7)),
                season_number: Some(1),
                episode_ids: vec![id(10), id(11)],
                episode_file_id: Some(id(20)),
                include_series: Some(true),
                include_episode_file: Some(false),
                include_images: Some(true),
            },
            [get("/api/v3/episode")
                .query(&[
                    ("seriesId", "7"),
                    ("seasonNumber", "1"),
                    ("episodeIds", "10"),
                    ("episodeIds", "11"),
                    ("episodeFileId", "20"),
                    ("includeSeries", "true"),
                    ("includeEpisodeFile", "false"),
                    ("includeImages", "true"),
                ])
                .list()],
        ),
        row::<episodes::Get>(
            id(10),
            [get("/api/v3/episode/{id}").at("/api/v3/episode/10")],
        ),
        row::<episodes::SetMonitored>(
            (vec![id(10), id(11)], true),
            [put("/api/v3/episode/monitor")
                .json(json!({"episodeIds": [10, 11], "monitored": true}))
                .list()],
        ),
        row::<episode_files::List>(
            EpisodeFileQuery {
                series_id: Some(id(7)),
                episode_file_ids: vec![id(20), id(21)],
            },
            [get("/api/v3/episodefile")
                .query(&[
                    ("seriesId", "7"),
                    ("episodeFileIds", "20"),
                    ("episodeFileIds", "21"),
                ])
                .list()],
        ),
        row::<episode_files::Get>(
            id(20),
            [get("/api/v3/episodefile/{id}").at("/api/v3/episodefile/20")],
        ),
        row::<episode_files::Update>(
            EpisodeFileResource {
                id: Some(id(20)),
                release_group: Some("NTb".to_owned()),
                ..EpisodeFileResource::default()
            },
            [put("/api/v3/episodefile/{id}")
                .at("/api/v3/episodefile/20")
                .json(json!({"id": 20, "releaseGroup": "NTb"}))],
        ),
        row::<episode_files::BulkUpdate>(
            vec![EpisodeFileResource {
                id: Some(id(20)),
                release_group: Some("NTb".to_owned()),
                ..EpisodeFileResource::default()
            }],
            [put("/api/v3/episodefile/bulk")
                .json(json!([{"id": 20, "releaseGroup": "NTb"}]))
                .list()],
        ),
        row::<episode_files::Delete>(
            id(20),
            [delete("/api/v3/episodefile/{id}").at("/api/v3/episodefile/20")],
        ),
        row::<episode_files::BulkDelete>(
            vec![id(20), id(21)],
            [
                get("/api/v3/episodefile")
                    .query(&[("episodeFileIds", "20"), ("episodeFileIds", "21")])
                    .reply(json!([{"id": 20, "seriesId": 7}, {"id": 21, "seriesId": 7}])),
                delete("/api/v3/episodefile/bulk").json(json!({"episodeFileIds": [20, 21]})),
            ],
        ),
    ]
}

#[cfg(feature = "v5")]
pub(crate) fn v5_rows() -> Vec<Row> {
    vec![row::<series::UpdateSeason>(
        (
            id(7),
            SeasonResource {
                season_number: Some(2),
                monitored: Some(true),
                ..SeasonResource::default()
            },
        ),
        [
            super::harness::detect_v5(),
            put("/api/v5/series/{id}/season")
                .at("/api/v5/series/7/season")
                .json(json!({"seasonNumber": 2, "monitored": true})),
        ],
    )]
}
