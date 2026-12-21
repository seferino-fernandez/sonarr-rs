//! Offline integration tests for the `v5` feature's capabilities on
//! [`SonarrClient`](sonarr_core::SonarrClient) — `statistics().get`,
//! `history().for_season`, `history().for_episode`,
//! `series().update_season` and `releases().decisions`. Each checks the
//! server's version through `GET /api` before sending anything under
//! `/api/v5`. The whole file compiles only with the `v5` feature.

use sonarr_core::client::StatisticsQuery;
use sonarr_core::models::v5::DownloadRejectionReason;
use sonarr_core::models::{
    DownloadProtocol, EpisodeHistoryEventType, RejectionType, SeasonResource, SeriesTypes,
};
use sonarr_core::testing::{Canned, InMemory, RecordedBody};
use sonarr_core::{Error, Method};

use crate::common::{client_for, fixture, id, ids, memory, off_schema_memory};

/// `memory` with `GET /api` answering as a server with `app_version` and
/// the API description `body`.
fn api_root(memory: InMemory, app_version: &str, body: &serde_json::Value) -> InMemory {
    memory.respond_with(
        Method::GET,
        "/api",
        Canned::json(200, body).header("X-Application-Version", app_version),
    );
    memory
}

/// A Sonarr v5 server: `GET /api` reports v5 as current.
fn v5_server() -> InMemory {
    v5_server_on(memory())
}

/// [`v5_server`] for answers the documents do not allow.
fn off_schema_v5_server() -> InMemory {
    v5_server_on(off_schema_memory())
}

fn v5_server_on(memory: InMemory) -> InMemory {
    api_root(
        memory,
        "5.0.0.123",
        &serde_json::json!({"current": "v5", "deprecated": ["v3"]}),
    )
}

/// A Sonarr v4 server: `GET /api` reports only v3.
fn v4_server() -> InMemory {
    api_root(
        memory(),
        "4.0.15.2941",
        &serde_json::json!({"current": "v3", "deprecated": []}),
    )
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

/// Asserts the client sent exactly `GET /api`, then `method v5_path` with
/// exactly `query` and `body`.
fn assert_detect_then_sent(
    memory: &InMemory,
    method: &Method,
    v5_path: &str,
    query: &[(&str, &str)],
    body: &RecordedBody,
) {
    let seen: Vec<_> = memory
        .requests()
        .into_iter()
        .map(|r| (r.method, r.path, r.query, r.body))
        .collect();
    assert_eq!(
        seen,
        [
            (Method::GET, "/api".to_owned(), vec![], RecordedBody::None),
            (
                method.clone(),
                v5_path.to_owned(),
                pairs(query),
                body.clone()
            ),
        ]
    );
}

/// Asserts the client sent exactly `GET /api`, then `GET {v5_path}` with
/// exactly `query` and no body.
fn assert_detect_then(memory: &InMemory, v5_path: &str, query: &[(&str, &str)]) {
    assert_detect_then_sent(memory, &Method::GET, v5_path, query, &RecordedBody::None);
}

/// The paths of every request the client sent.
fn paths(memory: &InMemory) -> Vec<String> {
    memory.requests().into_iter().map(|r| r.path).collect()
}

/// A `StatisticsResource` in the vendored v5 schema's shape.
fn statistics_body() -> serde_json::Value {
    fixture("v5", "statistics")
}

/// A `HistoryResource` in the vendored v5 schema's shape.
fn history_record(id: i32, episode_id: i32, event_type: &str) -> serde_json::Value {
    let mut record = fixture("v5", "history_record");
    if let Some(fields) = record.as_object_mut() {
        fields.insert("id".to_owned(), id.into());
        fields.insert("episodeId".to_owned(), episode_id.into());
        fields.insert("eventType".to_owned(), event_type.into());
    }
    record
}

fn every_statistics_filter() -> StatisticsQuery {
    StatisticsQuery {
        root_folder_paths: vec!["/tv".to_owned(), "/anime".to_owned()],
        root_folder_paths_not: Some(true),
        tag_ids: ids([2, 5]),
        tag_ids_not: Some(false),
        quality_profile_ids: ids([4, 6]),
        quality_profile_ids_not: Some(true),
        monitored: Some(true),
        series_types: vec![SeriesTypes::Standard, SeriesTypes::Anime],
        series_types_not: Some(false),
    }
}

fn assert_unsupported_v4(error: &Error) {
    assert!(
        matches!(
            error,
            Error::Unsupported { needs: "Sonarr v5", found: Some(found) } if found == "4.0.15.2941"
        ),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "requires Sonarr v5; server version is 4.0.15.2941"
    );
}

// ----- statistics ----------------------------------------------------------

#[tokio::test]
async fn statistics_sends_every_filter_under_v5_and_parses_the_resource() {
    let memory = v5_server();
    memory.respond(Method::GET, "/api/v5/statistics", 200, statistics_body());

    let stats = client_for(&memory)
        .statistics()
        .get(every_statistics_filter())
        .await
        .unwrap();

    assert_detect_then(
        &memory,
        "/api/v5/statistics",
        &[
            ("rootFolderPaths", "/tv"),
            ("rootFolderPaths", "/anime"),
            ("rootFolderPathsNot", "true"),
            ("tagIds", "2"),
            ("tagIds", "5"),
            ("tagIdsNot", "false"),
            ("qualityProfileIds", "4"),
            ("qualityProfileIds", "6"),
            ("qualityProfileIdsNot", "true"),
            ("monitored", "true"),
            ("seriesTypes", "standard"),
            ("seriesTypes", "anime"),
            ("seriesTypesNot", "false"),
        ],
    );
    assert_eq!(stats.series_count, Some(42));
    assert_eq!(stats.size_on_disk, Some(3_874_512_998_400));
    let profiles = stats.quality_profile_statistics.unwrap();
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].name, Some("HD-1080p".to_owned()));
    let qualities = stats.quality_statistics.unwrap();
    let quality = qualities[0].quality.as_ref().unwrap();
    assert_eq!(quality.name, Some("WEBDL-1080p".to_owned()));
    let tags = stats.tag_statistics.unwrap();
    assert_eq!(tags[0].label, Some("kids".to_owned()));
    assert!(stats.extra.is_empty(), "{:?}", stats.extra);
}

#[tokio::test]
async fn statistics_without_filters_sends_no_query() {
    let memory = v5_server();
    memory.respond(Method::GET, "/api/v5/statistics", 200, statistics_body());

    client_for(&memory)
        .statistics()
        .get(StatisticsQuery::default())
        .await
        .unwrap();

    assert_detect_then(&memory, "/api/v5/statistics", &[]);
}

#[tokio::test]
async fn statistics_reads_explicit_null_arrays_as_absent_and_keeps_empty_ones() {
    let memory = off_schema_v5_server();
    memory.respond(
        Method::GET,
        "/api/v5/statistics",
        200,
        serde_json::json!({
            "seriesCount": 0,
            "qualityProfileStatistics": null,
            "qualityStatistics": [],
        }),
    );

    let stats = client_for(&memory)
        .statistics()
        .get(StatisticsQuery::default())
        .await
        .unwrap();

    assert_eq!(stats.quality_profile_statistics, None);
    assert_eq!(stats.quality_statistics, Some(Vec::new()));
    assert_eq!(stats.tag_statistics, None);
}

#[tokio::test]
async fn statistics_on_a_v4_server_is_unsupported_and_sends_nothing_to_v5() {
    let memory = v4_server();

    let error = client_for(&memory)
        .statistics()
        .get(every_statistics_filter())
        .await
        .unwrap_err();

    assert_unsupported_v4(&error);
    assert_eq!(paths(&memory), ["/api"]);
}

// ----- history_season -------------------------------------------------------

#[tokio::test]
async fn history_season_sends_every_filter_under_v5_and_parses_the_records() {
    let memory = v5_server();
    memory.respond(
        Method::GET,
        "/api/v5/history/season",
        200,
        serde_json::json!([
            history_record(901, 3, "grabbed"),
            history_record(902, 4, "grabbed"),
        ]),
    );

    let records = client_for(&memory)
        .history()
        .for_season(
            id(12),
            1,
            sonarr_core::client::HistoryFilter {
                event_type: Some(EpisodeHistoryEventType::Grabbed),
                include_series: Some(true),
                include_episode: Some(true),
            },
        )
        .await
        .unwrap();

    assert_detect_then(
        &memory,
        "/api/v5/history/season",
        &[
            ("seriesId", "12"),
            ("seasonNumber", "1"),
            ("eventType", "grabbed"),
            ("includeSubresources", "series"),
            ("includeSubresources", "episode"),
        ],
    );
    let ids: Vec<_> = records.iter().map(|r| r.id).collect();
    assert_eq!(ids, [Some(id(901)), Some(id(902))]);
    assert_eq!(
        records[0].event_type,
        Some(EpisodeHistoryEventType::Grabbed)
    );
    assert!(records[0].extra.is_empty(), "{:?}", records[0].extra);
}

#[tokio::test]
async fn history_season_sends_season_zero_and_only_the_set_subresource() {
    let memory = v5_server();
    memory.respond(
        Method::GET,
        "/api/v5/history/season",
        200,
        serde_json::json!([]),
    );

    let records = client_for(&memory)
        .history()
        .for_season(
            id(12),
            0,
            sonarr_core::client::HistoryFilter {
                event_type: None,
                include_series: Some(false),
                include_episode: Some(true),
            },
        )
        .await
        .unwrap();

    assert_eq!(records, [] as [sonarr_core::models::HistoryResource; 0]);
    assert_detect_then(
        &memory,
        "/api/v5/history/season",
        &[
            ("seriesId", "12"),
            ("seasonNumber", "0"),
            ("includeSubresources", "episode"),
        ],
    );
}

#[tokio::test]
async fn history_season_on_a_v4_server_is_unsupported_and_sends_nothing_to_v5() {
    let memory = v4_server();

    let error = client_for(&memory)
        .history()
        .for_season(
            id(12),
            1,
            sonarr_core::client::HistoryFilter {
                event_type: None,
                include_series: Some(true),
                include_episode: Some(true),
            },
        )
        .await
        .unwrap_err();

    assert_unsupported_v4(&error);
    assert_eq!(paths(&memory), ["/api"]);
}

// ----- history_episode ------------------------------------------------------

#[tokio::test]
async fn history_episode_sends_every_filter_under_v5_and_parses_the_records() {
    let memory = v5_server();
    memory.respond(
        Method::GET,
        "/api/v5/history/episode",
        200,
        serde_json::json!([history_record(903, 4, "downloadFolderImported"),]),
    );

    let records = client_for(&memory)
        .history()
        .for_episode(
            id(4),
            sonarr_core::client::HistoryFilter {
                event_type: Some(EpisodeHistoryEventType::DownloadFolderImported),
                include_series: Some(true),
                include_episode: Some(true),
            },
        )
        .await
        .unwrap();

    assert_detect_then(
        &memory,
        "/api/v5/history/episode",
        &[
            ("episodeId", "4"),
            ("eventType", "downloadFolderImported"),
            ("includeSubresources", "series"),
            ("includeSubresources", "episode"),
        ],
    );
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].episode_id, Some(id(4)));
    assert_eq!(
        records[0].event_type,
        Some(EpisodeHistoryEventType::DownloadFolderImported)
    );
}

#[tokio::test]
async fn history_episode_without_filters_sends_only_the_episode_id() {
    let memory = v5_server();
    memory.respond(
        Method::GET,
        "/api/v5/history/episode",
        200,
        serde_json::json!([]),
    );

    client_for(&memory)
        .history()
        .for_episode(
            id(4),
            sonarr_core::client::HistoryFilter {
                event_type: None,
                include_series: Some(false),
                include_episode: Some(false),
            },
        )
        .await
        .unwrap();

    assert_detect_then(&memory, "/api/v5/history/episode", &[("episodeId", "4")]);
}

#[tokio::test]
async fn history_episode_on_a_v4_server_is_unsupported_and_sends_nothing_to_v5() {
    let memory = v4_server();

    let error = client_for(&memory)
        .history()
        .for_episode(
            id(4),
            sonarr_core::client::HistoryFilter {
                event_type: None,
                include_series: Some(true),
                include_episode: Some(false),
            },
        )
        .await
        .unwrap_err();

    assert_unsupported_v4(&error);
    assert_eq!(paths(&memory), ["/api"]);
}

// ----- season_update --------------------------------------------------------

/// A `SeasonResource` in the vendored v5 schema's shape, with the v5-only
/// `monitoredEpisodeCount` in its statistics and one key no schema has, to
/// prove `extra` round-trips.
#[expect(
    clippy::indexing_slicing,
    reason = "the fixture is a JSON object, so indexing it inserts rather than panics"
)]
fn season_body(season_number: i32) -> serde_json::Value {
    let mut season = fixture("v5", "season");
    season["seasonNumber"] = serde_json::json!(season_number);
    season["futureField"] = serde_json::json!({"kept": true});
    season
}

/// `value` with every `null` object member removed: the models read an
/// explicit `null` as absent and never write `null` back.
fn without_nulls(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(object) => object
            .into_iter()
            .filter(|(_, member)| !member.is_null())
            .map(|(key, member)| (key, without_nulls(member)))
            .collect(),
        serde_json::Value::Array(items) => items.into_iter().map(without_nulls).collect(),
        other @ (serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_)) => other,
    }
}

#[expect(
    clippy::unwrap_used,
    reason = "a fixture the test wrote itself always round-trips through serde"
)]
fn season_from(body: &serde_json::Value) -> SeasonResource {
    serde_json::from_value(body.clone()).unwrap()
}

#[tokio::test]
async fn season_update_puts_the_season_under_v5_and_parses_the_result() {
    let memory = v5_server();
    let body = season_body(1);
    let mut saved = body.clone();
    saved["monitored"] = true.into();
    memory.respond(Method::PUT, "/api/v5/series/{id}/season", 200, &saved);

    let season = client_for(&memory)
        .series()
        .update_season(id(7), season_from(&body))
        .await
        .unwrap();

    assert_detect_then_sent(
        &memory,
        &Method::PUT,
        "/api/v5/series/7/season",
        &[],
        &RecordedBody::Json(body.clone()),
    );
    assert_eq!(season.season_number, Some(1));
    assert_eq!(season.monitored, Some(true));
    assert_eq!(season.title, Some("Half Loop".to_owned()));
    let statistics = season.statistics.as_ref().unwrap();
    assert_eq!(statistics.episode_file_count, Some(9));
    assert_eq!(statistics.size_on_disk, Some(36_178_888_887));
    assert_eq!(
        statistics.extra.get("monitoredEpisodeCount"),
        Some(&serde_json::json!(9))
    );
    let images = season.images.clone().unwrap();
    assert_eq!(images.len(), 1);
    assert_eq!(
        season.extra.get("futureField"),
        Some(&serde_json::json!({"kept": true}))
    );
    assert_eq!(serde_json::to_value(&season).unwrap(), saved);
}

#[tokio::test]
async fn season_update_sends_season_zero() {
    let memory = v5_server();
    let body = serde_json::json!({"seasonNumber": 0, "monitored": true});
    memory.respond(Method::PUT, "/api/v5/series/{id}/season", 200, &body);

    let season = client_for(&memory)
        .series()
        .update_season(id(7), season_from(&body))
        .await
        .unwrap();

    assert_detect_then_sent(
        &memory,
        &Method::PUT,
        "/api/v5/series/7/season",
        &[],
        &RecordedBody::Json(body.clone()),
    );
    assert_eq!(season.season_number, Some(0));
}

#[tokio::test]
async fn season_update_on_a_v4_server_is_unsupported_and_sends_nothing_to_v5() {
    let memory = v4_server();

    let error = client_for(&memory)
        .series()
        .update_season(id(7), season_from(&season_body(1)))
        .await
        .unwrap_err();

    assert_unsupported_v4(&error);
    assert_eq!(paths(&memory), ["/api"]);
}

#[tokio::test]
async fn season_update_rejects_a_season_without_a_season_number_before_any_request() {
    let memory = memory();
    let mut body = season_body(1);
    body.as_object_mut().unwrap().remove("seasonNumber");

    let error = client_for(&memory)
        .series()
        .update_season(id(7), season_from(&body))
        .await
        .unwrap_err();

    assert!(
        matches!(&error, Error::InvalidInput { message, .. } if message.contains("seasonNumber")),
        "{error:?}"
    );
    assert_eq!(memory.requests(), Vec::new());
}

#[tokio::test]
async fn season_update_maps_a_404_to_series_not_found() {
    let memory = v5_server();
    memory.respond_with(
        Method::PUT,
        "/api/v5/series/{id}/season",
        Canned::text(404, ""),
    );

    let error = client_for(&memory)
        .series()
        .update_season(id(7), season_from(&season_body(1)))
        .await
        .unwrap_err();

    assert!(
        matches!(&error, Error::NotFound { kind: "Series", id } if id == "7"),
        "{error:?}"
    );
}

// ----- release_decisions ----------------------------------------------------

/// Two v5 `ReleaseResource`s in the vendored v5 schema's shape: an approved
/// release grabbed before, and a rejected one with two rejections, one of
/// them a reason this crate does not know. The rejected release and its
/// decision each carry one key no schema has, to prove `extra` round-trips.
fn release_decisions_body() -> serde_json::Value {
    serde_json::json!([approved_release(), rejected_release()])
}

/// The approved release, grabbed before.
fn approved_release() -> serde_json::Value {
    serde_json::json!({
        "id": 0,
        "parsedInfo": {
            "releaseGroup": "GRP",
            "seriesTitle": "Show",
            "seasonNumber": 0,
            "seasonNumbers": [0],
            "episodeNumbers": [11],
            "fullSeason": false,
            "special": true
        },
        "release": {
            "guid": "guid-approved",
            "indexerId": 3,
            "indexer": "Indexer A",
            "title": "Show.S00E11.1080p.WEB-DL",
            "protocol": "torrent",
            "size": 1_500_000_000_i64,
            "age": 2,
            "ageHours": 50.5,
            "ageMinutes": 3030.0,
            "seeders": 42,
            "leechers": null,
            "publishDate": "2026-11-04T10:00:00Z",
            "indexerFlags": 0
        },
        "decision": {
            "approved": true,
            "temporarilyRejected": false,
            "rejected": false,
            "rejections": []
        },
        "history": {
            "grabbed": "2026-11-05T12:30:00Z",
            "failed": null
        },
        "qualityWeight": 1500,
        "releaseWeight": 1,
        "episodeRequested": true,
        "downloadAllowed": true,
        "customFormatScore": 0
    })
}

/// The rejected release, with an unknown rejection reason and unknown keys.
fn rejected_release() -> serde_json::Value {
    serde_json::json!({
        "id": 0,
        "parsedInfo": {
            "releaseGroup": "CAMGRP",
            "seriesTitle": "Show",
            "seasonNumber": 0,
            "seasonNumbers": [0],
            "episodeNumbers": [11]
        },
        "release": {
            "guid": "guid-rejected",
            "indexerId": 4,
            "indexer": "Indexer B",
            "title": "Show.S00E11.CAM",
            "protocol": "usenet",
            "size": 700_000_000_i64,
            "age": 0,
            "ageHours": 1.25,
            "ageMinutes": 75.0,
            "seeders": null,
            "publishDate": "2026-11-06T08:45:00Z",
            "indexerFlags": 0
        },
        "decision": {
            "approved": false,
            "temporarilyRejected": false,
            "rejected": true,
            "rejections": [
                {
                    "message": "CAM is not wanted in profile",
                    "reason": "qualityNotWanted",
                    "type": "permanent"
                },
                {
                    "message": "Waiting for a future check",
                    "reason": "someFutureReason",
                    "type": "temporary"
                }
            ],
            "unknownDecisionKey": "kept"
        },
        "history": {
            "grabbed": null,
            "failed": null
        },
        "qualityWeight": 100,
        "releaseWeight": 2,
        "episodeRequested": true,
        "downloadAllowed": false,
        "customFormatScore": 0,
        "unknownReleaseKey": {"nested": 1}
    })
}

fn mount_release_decisions(memory: &InMemory) {
    memory.respond(
        Method::GET,
        "/api/v5/release",
        200,
        release_decisions_body(),
    );
}

#[tokio::test]
async fn release_decisions_sends_every_filter_under_v5_and_parses_typed_decisions() {
    let memory = off_schema_v5_server();
    mount_release_decisions(&memory);

    let releases = client_for(&memory)
        .releases()
        .decisions(id(7), Some(id(11)), Some(0))
        .await
        .unwrap();

    assert_detect_then(
        &memory,
        "/api/v5/release",
        &[
            ("seriesId", "7"),
            ("episodeId", "11"),
            ("seasonNumber", "0"),
        ],
    );
    assert_eq!(releases.len(), 2);

    let approved = &releases[0];
    let decision = approved.decision.as_ref().unwrap();
    assert_eq!(decision.approved, Some(true));
    assert_eq!(decision.temporarily_rejected, Some(false));
    assert_eq!(decision.rejected, Some(false));
    assert_eq!(decision.rejections, Some(vec![]));
    let release = approved.release.as_ref().unwrap();
    assert_eq!(release.guid, Some("guid-approved".to_owned()));
    assert_eq!(release.indexer_id, Some(id(3)));
    assert_eq!(release.protocol, Some(DownloadProtocol::Torrent));
    assert_eq!(release.size, Some(1_500_000_000));
    assert_eq!(release.seeders, Some(42));
    let history = approved.history.as_ref().unwrap();
    assert!(history.grabbed.is_some());
    assert_eq!(history.failed, None);
    let parsed = approved.parsed_info.as_ref().unwrap();
    assert_eq!(parsed.season_number, Some(0));
    assert_eq!(
        parsed.extra.get("seasonNumbers"),
        Some(&serde_json::json!([0]))
    );

    let rejected = &releases[1];
    let rejected_decision = rejected.decision.as_ref().unwrap();
    assert_eq!(rejected_decision.approved, Some(false));
    assert_eq!(rejected_decision.temporarily_rejected, Some(false));
    assert_eq!(rejected_decision.rejected, Some(true));
    let rejections = rejected_decision.rejections.clone().unwrap();
    assert_eq!(rejections.len(), 2);
    assert_eq!(
        rejections[0].reason,
        Some(DownloadRejectionReason::QualityNotWanted)
    );
    assert_eq!(rejections[0].r#type, Some(RejectionType::Permanent));
    assert_eq!(
        rejections[0].message,
        Some("CAM is not wanted in profile".to_owned())
    );
    assert_eq!(
        rejections[1].reason,
        Some(DownloadRejectionReason::Other("someFutureReason".into()))
    );
    assert_eq!(rejections[1].r#type, Some(RejectionType::Temporary));
    let rejected_info = &rejected.parsed_info.as_ref().unwrap().extra;
    assert_eq!(
        rejected_info.get("seasonNumbers"),
        Some(&serde_json::json!([0]))
    );

    let reserialized = serde_json::to_value(rejected).unwrap();
    assert_eq!(
        reserialized["decision"]["rejections"][1]["reason"],
        "someFutureReason"
    );
    assert_eq!(reserialized["decision"]["unknownDecisionKey"], "kept");
    assert_eq!(
        reserialized["unknownReleaseKey"],
        serde_json::json!({"nested": 1})
    );
    let expected = without_nulls(release_decisions_body()[1].clone());
    assert_eq!(reserialized, expected);
}

#[tokio::test]
async fn release_decisions_with_only_a_series_sends_only_the_series_id() {
    let memory = off_schema_v5_server();
    mount_release_decisions(&memory);

    client_for(&memory)
        .releases()
        .decisions(id(7), None, None)
        .await
        .unwrap();

    assert_detect_then(&memory, "/api/v5/release", &[("seriesId", "7")]);
}

#[tokio::test]
async fn release_decisions_on_a_v4_server_is_unsupported_and_sends_nothing_to_v5() {
    let memory = v4_server();

    let error = client_for(&memory)
        .releases()
        .decisions(id(7), Some(id(11)), Some(0))
        .await
        .unwrap_err();

    assert_unsupported_v4(&error);
    assert_eq!(paths(&memory), ["/api"]);
}

// ----- detection -----------------------------------------------------------

#[tokio::test]
async fn a_401_from_detection_is_returned_instead_of_unsupported() {
    let memory = memory();
    memory.respond_with(Method::GET, "/api", Canned::text(401, ""));

    let error = client_for(&memory)
        .statistics()
        .get(StatisticsQuery::default())
        .await
        .unwrap_err();

    assert!(matches!(error, Error::Authentication), "{error:?}");
    assert_eq!(paths(&memory), ["/api"]);
}

#[tokio::test]
async fn detection_is_cached_across_v5_calls() {
    let memory = v5_server();
    memory.respond(
        Method::GET,
        "/api/v5/history/episode",
        200,
        serde_json::json!([]),
    );

    let client = client_for(&memory);
    client
        .history()
        .for_episode(
            id(4),
            sonarr_core::client::HistoryFilter {
                event_type: None,
                include_series: Some(false),
                include_episode: Some(false),
            },
        )
        .await
        .unwrap();
    client
        .history()
        .for_episode(
            id(5),
            sonarr_core::client::HistoryFilter {
                event_type: None,
                include_series: Some(false),
                include_episode: Some(false),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        paths(&memory),
        ["/api", "/api/v5/history/episode", "/api/v5/history/episode"]
    );
}
