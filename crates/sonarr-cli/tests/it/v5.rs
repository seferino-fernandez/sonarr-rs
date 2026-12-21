//! The `v5` feature's commands: `sonarr statistics`, `sonarr history season`,
//! `sonarr history episode`, `sonarr series season-update` and
//! `sonarr releases decisions`.

use predicates::prelude::PredicateBooleanExt;
use predicates::str::{contains, diff, is_match};
use serde_json::json;
use sonarr_core::Method;
use sonarr_core::testing::{Canned, InMemory};

use crate::common::memory;
use crate::common::{Assert, fixture, json_body, sent, sonarr};

/// `sonarr args` run against `memory`.
fn sonarr_against(memory: &InMemory, args: &[&str]) -> Assert {
    sonarr().against(memory).args(args).assert()
}

/// An in-memory transport for tests of responses from a newer server, such as
/// unknown enum values.
fn off_schema_memory() -> InMemory {
    InMemory::new()
}

/// `memory`, with `GET /api` answering as a server with `app_version` and
/// the API description `body`.
fn api_root(memory: InMemory, app_version: &str, body: &serde_json::Value) -> InMemory {
    memory.respond_with(
        Method::GET,
        "/api",
        Canned::json(200, body).header("X-Application-Version", app_version),
    );
    memory
}

/// A Sonarr v5 server answering from `memory`: `GET /api` reports v5 as
/// current.
fn v5_server_on(memory: InMemory) -> InMemory {
    api_root(memory, "5.0.0.3001", &fixture("v3", "api_info_v5_current"))
}

/// A Sonarr v5 server.
fn v5_server() -> InMemory {
    v5_server_on(memory())
}

/// A Sonarr v4 server answering from `memory`: `GET /api` reports v3 as
/// current.
fn v4_server_on(memory: InMemory) -> InMemory {
    api_root(memory, "4.0.15.2941", &fixture("v3", "api_info_v3_current"))
}

/// A Sonarr v4 server.
fn v4_server() -> InMemory {
    v4_server_on(memory())
}

/// The query pairs of the last request `memory` received.
fn last_query(memory: &InMemory) -> Vec<(String, String)> {
    memory
        .requests()
        .pop()
        .map_or_default(|request| request.query)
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

/// `expected` as owned query pairs.
fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

/// Library statistics with no per-quality or per-tag breakdown, which the
/// card leaves out.
#[expect(
    clippy::expect_used,
    reason = "the statistics fixture is a JSON object"
)]
fn statistics_body() -> serde_json::Value {
    let mut body = fixture("v5", "statistics");
    let fields = body.as_object_mut().expect("an object");
    fields.insert("qualityStatistics".to_owned(), json!([]));
    fields.insert("tagStatistics".to_owned(), serde_json::Value::Null);
    body
}

/// The history record fixture as record `id` of `event_type` for episode
/// `episode_id`.
#[expect(
    clippy::expect_used,
    reason = "the history record fixture is a JSON object"
)]
fn history_record(id: i32, episode_id: i32, event_type: &str) -> serde_json::Value {
    let mut record = fixture("v5", "history_record");
    let fields = record.as_object_mut().expect("an object");
    fields.insert("id".to_owned(), id.into());
    fields.insert("episodeId".to_owned(), episode_id.into());
    fields.insert("eventType".to_owned(), event_type.into());
    record
}

const UNSUPPORTED: &str = "sonarr: requires Sonarr v5; server version is 4.0.15.2941\n";

// ----- statistics ----------------------------------------------------------

/// Every `statistics get` filter, each given twice where it repeats.
const EVERY_STATISTICS_FILTER: [&str; 22] = [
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
    "true",
    "--series-type",
    "standard",
    "--series-type",
    "anime",
    "--series-types-not",
];

#[test]
fn statistics_sends_every_filter_and_renders_the_card() {
    let memory = v5_server();
    memory.respond(Method::GET, "/api/v5/statistics", 200, statistics_body());

    sonarr_against(&memory, &EVERY_STATISTICS_FILTER)
        .success()
        .stdout(
            contains("Library statistics")
                .and(is_match(r"(?m)^\s+Total\s+42$").unwrap())
                .and(contains("Size On Disk   3.5 TiB"))
                .and(contains("Quality Profiles"))
                .and(contains("HD-1080p"))
                .and(contains("Qualities").not())
                .and(contains("Tags").not()),
        );

    assert_eq!(sent(&memory), ["GET /api", "GET /api/v5/statistics"]);
    assert_eq!(
        last_query(&memory),
        pairs(&[
            ("rootFolderPaths", "/tv"),
            ("rootFolderPaths", "/anime"),
            ("rootFolderPathsNot", "true"),
            ("tagIds", "2"),
            ("tagIds", "5"),
            ("tagIdsNot", "true"),
            ("qualityProfileIds", "4"),
            ("qualityProfileIdsNot", "true"),
            ("monitored", "true"),
            ("seriesTypes", "standard"),
            ("seriesTypes", "anime"),
            ("seriesTypesNot", "true"),
        ])
    );
}

#[test]
fn statistics_without_flags_sends_no_query_and_json_is_the_resource() {
    let memory = v5_server();
    memory.respond(Method::GET, "/api/v5/statistics", 200, statistics_body());

    let assert = sonarr_against(&memory, &["--output", "json", "statistics", "get"]).success();
    let stdout: serde_json::Value = serde_json::from_str(&assert.get_output().out).unwrap();
    assert_eq!(stdout, without_nulls(statistics_body()));

    assert_eq!(sent(&memory), ["GET /api", "GET /api/v5/statistics"]);
    assert_eq!(last_query(&memory), [] as [(String, String); 0]);
}

#[test]
fn statistics_on_a_v4_server_fails_with_the_unsupported_message() {
    let memory = v4_server();
    memory.respond(Method::GET, "/api/v5/statistics", 200, statistics_body());

    sonarr_against(&memory, &["statistics", "get"])
        .code(1)
        .stdout(diff(""))
        .stderr(diff(UNSUPPORTED));

    assert_eq!(sent(&memory), ["GET /api"]);
}

// ----- history season -------------------------------------------------------

#[test]
fn history_season_sends_every_option_and_renders_the_records() {
    let memory = v5_server();
    memory.respond(
        Method::GET,
        "/api/v5/history/season",
        200,
        json!([history_record(901, 3, "grabbed")]),
    );

    sonarr_against(
        &memory,
        &[
            "history",
            "season",
            "12",
            "0",
            "--event-type",
            "grabbed",
            "--include-series",
            "--include-episode",
        ],
    )
    .success()
    .stdout(
        contains("901")
            .and(contains("Grabbed"))
            .and(contains("Severance.S01E02")),
    );

    assert_eq!(sent(&memory), ["GET /api", "GET /api/v5/history/season"]);
    assert_eq!(
        last_query(&memory),
        pairs(&[
            ("seriesId", "12"),
            ("seasonNumber", "0"),
            ("eventType", "grabbed"),
            ("includeSubresources", "series"),
            ("includeSubresources", "episode"),
        ])
    );
}

#[test]
fn history_season_on_a_v4_server_fails_with_the_unsupported_message() {
    let memory = v4_server();
    memory.respond(Method::GET, "/api/v5/history/season", 200, json!([]));

    sonarr_against(&memory, &["history", "season", "12", "1"])
        .code(1)
        .stdout(diff(""))
        .stderr(diff(UNSUPPORTED));

    assert_eq!(sent(&memory), ["GET /api"]);
}

// ----- history episode ------------------------------------------------------

#[test]
fn history_episode_sends_its_options_and_renders_the_records() {
    let memory = v5_server();
    memory.respond(
        Method::GET,
        "/api/v5/history/episode",
        200,
        json!([history_record(903, 4, "downloadFolderImported")]),
    );

    sonarr_against(
        &memory,
        &[
            "--output",
            "csv",
            "history",
            "episode",
            "4",
            "--event-type",
            "download-folder-imported",
            "--include-episode",
        ],
    )
    .success()
    .stdout(diff(
        "ID,Event,Series ID,Episode ID,Source Title,Date\n\
         903,Download Folder Imported,12,4,Severance.S01E02.Half.Loop.1080p.ATVP.WEB-DL.DDP5.1.H.264-NTb,2026-10-18T21:04:11Z\n",
    ));

    assert_eq!(sent(&memory), ["GET /api", "GET /api/v5/history/episode"]);
    assert_eq!(
        last_query(&memory),
        pairs(&[
            ("episodeId", "4"),
            ("eventType", "downloadFolderImported"),
            ("includeSubresources", "episode"),
        ])
    );
}

#[test]
fn history_episode_with_no_records_says_so() {
    let memory = v5_server();
    memory.respond(Method::GET, "/api/v5/history/episode", 200, json!([]));

    sonarr_against(&memory, &["history", "episode", "4"])
        .success()
        .stdout(diff("No history records.\n"));

    assert_eq!(sent(&memory), ["GET /api", "GET /api/v5/history/episode"]);
    assert_eq!(last_query(&memory), pairs(&[("episodeId", "4")]));
}

#[test]
fn history_episode_on_a_v4_server_fails_with_the_unsupported_message() {
    let memory = v4_server();
    memory.respond(Method::GET, "/api/v5/history/episode", 200, json!([]));

    sonarr_against(&memory, &["history", "episode", "4"])
        .code(1)
        .stdout(diff(""))
        .stderr(diff(UNSUPPORTED));

    assert_eq!(sent(&memory), ["GET /api"]);
}

// ----- series season-update -------------------------------------------------

/// A `SeasonResource` in the vendored v5 schema's shape, plus one key no
/// schema has, which must reach Sonarr unchanged.
fn season_body(season_number: i32, monitored: bool) -> serde_json::Value {
    json!({
        "seasonNumber": season_number,
        "monitored": monitored,
        "title": "Half Loop",
        "statistics": {
            "episodeFileCount": 7,
            "episodeCount": 9,
            "totalEpisodeCount": 9,
            "monitoredEpisodeCount": 9,
            "sizeOnDisk": 36_178_888_887_i64,
            "percentOfEpisodes": 77.8
        },
        "images": [],
        "futureField": {"kept": true}
    })
}

/// `sonarr args` run against `memory` with `stdin` piped in.
fn sonarr_with_stdin(memory: &InMemory, args: &[&str], stdin: &str) -> Assert {
    sonarr()
        .against(memory)
        .args(args)
        .write_stdin(stdin)
        .assert()
}

#[test]
fn season_update_puts_the_file_and_prints_the_response_as_json() {
    let memory = v5_server();
    let saved = season_body(1, true);
    memory.respond(
        Method::PUT,
        "/api/v5/series/{id}/season",
        200,
        saved.clone(),
    );
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("season.json");
    std::fs::write(&file, season_body(1, false).to_string()).unwrap();

    let assert = sonarr_against(
        &memory,
        &[
            "--output",
            "json",
            "series",
            "season-update",
            "7",
            file.to_str().unwrap(),
        ],
    )
    .success();

    let stdout: serde_json::Value = serde_json::from_str(&assert.get_output().out).unwrap();
    assert_eq!(stdout, saved);
    assert_eq!(sent(&memory), ["GET /api", "PUT /api/v5/series/7/season"]);
    let request = memory.requests().pop().unwrap();
    assert_eq!(json_body(&request), &season_body(1, false));
}

#[test]
fn season_update_reads_stdin_and_renders_the_card() {
    let memory = v5_server();
    memory.respond(
        Method::PUT,
        "/api/v5/series/{id}/season",
        200,
        season_body(0, true),
    );
    let body = season_body(0, false);

    sonarr_with_stdin(
        &memory,
        &["series", "season-update", "7", "-"],
        &body.to_string(),
    )
    .success()
    .stdout(
        contains("Specials · Half Loop")
            .and(is_match(r"(?m)^\s*Monitored\s+Yes$").unwrap())
            .and(is_match(r"(?m)^\s*Episodes\s+7/9$").unwrap())
            .and(is_match(r"(?m)^\s*Size on disk\s+33.7 GiB$").unwrap()),
    );

    assert_eq!(sent(&memory), ["GET /api", "PUT /api/v5/series/7/season"]);
    let request = memory.requests().pop().unwrap();
    assert_eq!(json_body(&request), &body);
}

#[test]
fn season_update_rejects_malformed_json_before_any_request() {
    let memory = memory();

    sonarr_with_stdin(&memory, &["series", "season-update", "7", "-"], "{not json")
        .failure()
        .stdout(diff(""))
        .stderr(contains("invalid season JSON"));

    assert_eq!(sent(&memory), [] as [String; 0]);
}

#[test]
fn season_update_rejects_a_season_without_a_season_number_before_any_request() {
    let memory = memory();

    sonarr_with_stdin(
        &memory,
        &["series", "season-update", "7", "-"],
        r#"{"monitored": true}"#,
    )
    .failure()
    .stdout(diff(""))
    .stderr(contains("seasonNumber"));

    assert_eq!(sent(&memory), [] as [String; 0]);
}

/// Both input checks run in `prepare`: with no config at all they still
/// win over the missing API key.
#[test]
fn season_update_checks_its_input_before_configuration_access() {
    for (stdin, message) in [
        ("{not json", "invalid season JSON"),
        (r#"{"monitored": true}"#, "seasonNumber"),
    ] {
        sonarr()
            .env("HOME", "/nonexistent")
            .args(["series", "season-update", "7", "-"])
            .write_stdin(stdin)
            .assert()
            .code(1)
            .stdout(diff(""))
            .stderr(contains(message).and(contains("API key").not()));
    }
}

#[test]
fn season_update_on_a_v4_server_fails_with_the_unsupported_message() {
    let memory = v4_server();
    memory.respond(
        Method::PUT,
        "/api/v5/series/{id}/season",
        200,
        season_body(1, true),
    );

    sonarr_with_stdin(
        &memory,
        &["series", "season-update", "7", "-"],
        &season_body(1, false).to_string(),
    )
    .code(1)
    .stdout(diff(""))
    .stderr(diff(UNSUPPORTED));

    assert_eq!(sent(&memory), ["GET /api"]);
}

// ----- releases decisions ---------------------------------------------------

/// Two v5 `ReleaseResource`s in the vendored v5 schema's shape: an approved
/// release grabbed before, and a rejected one with two rejections, one of
/// them a reason the CLI does not know. The rejected release and its decision
/// each carry one key no schema has.
fn release_decisions_body() -> serde_json::Value {
    json!([
        {
            "id": 0,
            "parsedInfo": {
                "releaseGroup": "GRP",
                "seriesTitle": "Show",
                "seasonNumber": 0,
                "seasonNumbers": [0],
                "episodeNumbers": [11]
            },
            "release": {
                "guid": "guid-approved",
                "indexerId": 3,
                "indexer": "Indexer A",
                "title": "Show.S00E11.1080p.WEB-DL",
                "protocol": "torrent",
                "size": 1_500_000_000_i64,
                "ageHours": 50.5,
                "seeders": 42,
                "publishDate": "2026-11-04T10:00:00Z"
            },
            "decision": {
                "approved": true,
                "temporarilyRejected": false,
                "rejected": false,
                "rejections": []
            },
            "history": {"grabbed": "2026-11-05T12:30:00Z", "failed": null},
            "episodeRequested": true,
            "downloadAllowed": true
        },
        {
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
                "ageHours": 1.25,
                "seeders": null,
                "publishDate": "2026-11-06T08:45:00Z"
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
            "history": {"grabbed": null, "failed": null},
            "episodeRequested": true,
            "downloadAllowed": false,
            "unknownReleaseKey": {"nested": 1}
        }
    ])
}

#[test]
fn releases_decisions_sends_its_options_and_renders_the_csv_columns() {
    let memory = v5_server_on(off_schema_memory());
    memory.respond(
        Method::GET,
        "/api/v5/release",
        200,
        release_decisions_body(),
    );

    let assert = sonarr_against(
        &memory,
        &[
            "releases",
            "decisions",
            "--series-id",
            "7",
            "--episode-id",
            "11",
            "--season",
            "0",
            "--output",
            "csv",
        ],
    )
    .success();
    let stdout = &assert.get_output().out;
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        lines,
        [
            "Title,Indexer ID,Protocol,Size,Age (h),Seeders,Approved,GUID,Decision,Rejections",
            "Show.S00E11.1080p.WEB-DL,3,Torrent,1500000000,50.5,42,true,guid-approved,approved,",
            "Show.S00E11.CAM,4,Usenet,700000000,1.25,,false,guid-rejected,rejected,\
             CAM is not wanted in profile; Waiting for a future check",
        ],
        "{stdout}"
    );

    assert_eq!(sent(&memory), ["GET /api", "GET /api/v5/release"]);
    assert_eq!(
        last_query(&memory),
        pairs(&[
            ("seriesId", "7"),
            ("episodeId", "11"),
            ("seasonNumber", "0")
        ])
    );
}

#[test]
fn releases_decisions_json_is_the_body() {
    let memory = v5_server_on(off_schema_memory());
    memory.respond(
        Method::GET,
        "/api/v5/release",
        200,
        release_decisions_body(),
    );

    let assert = sonarr_against(
        &memory,
        &[
            "--output",
            "json",
            "releases",
            "decisions",
            "--series-id",
            "7",
        ],
    )
    .success();
    let stdout: serde_json::Value = serde_json::from_str(&assert.get_output().out).unwrap();
    assert_eq!(stdout, without_nulls(release_decisions_body()));

    assert_eq!(sent(&memory), ["GET /api", "GET /api/v5/release"]);
    assert_eq!(last_query(&memory), pairs(&[("seriesId", "7")]));
}

#[test]
fn releases_decisions_on_a_v4_server_fails_with_the_unsupported_message() {
    let memory = v4_server_on(off_schema_memory());
    memory.respond(
        Method::GET,
        "/api/v5/release",
        200,
        release_decisions_body(),
    );

    sonarr_against(&memory, &["releases", "decisions", "--series-id", "7"])
        .code(1)
        .stdout(diff(""))
        .stderr(diff(UNSUPPORTED));

    assert_eq!(sent(&memory), ["GET /api"]);
}
