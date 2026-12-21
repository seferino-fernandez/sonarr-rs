//! Mutation receipts, release parsing, paging bounds, manual import, provider
//! tests, `commands run` and episode-file edits.

use std::process::ExitCode;

use predicates::Predicate as _;
use predicates::prelude::PredicateBooleanExt;
use predicates::str::{contains, diff, is_match};
use serde_json::json;
use sonarr_core::Method;
use sonarr_core::testing::{Canned, InMemory};

use crate::common::memory;
use crate::common::{
    Assert, assert_usage_error_before_configuration_access, json_body, only_request, run_against,
    sent, sonarr,
};

/// Runs `sonarr` against `memory` with `args`, expects exit status `code`,
/// and returns its stdout and stderr.
fn run_against_code(memory: &InMemory, args: &[&str], code: u8) -> (String, String) {
    let assert = sonarr().against(memory).args(args).assert().code(code);
    let output = assert.get_output();
    (output.out.clone(), output.err.clone())
}

/// Runs `sonarr` with `args` and no configuration, for assertions.
fn run_unconfigured(args: &[&str]) -> Assert {
    sonarr().args(args).assert()
}

/// A successful response with an empty body.
fn empty_ok() -> Canned {
    Canned::text(200, "")
}

#[test]
fn series_delete_prints_json_receipt() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/series/{id}", empty_ok());

    let stdout = run_against(&memory, &["--output", "json", "series", "delete", "5"]);
    let receipt: serde_json::Value = serde_json::from_str(&stdout).expect("receipt is JSON");
    assert_eq!(
        receipt,
        json!({"operation": "delete", "seriesIds": [5], "count": 1, "queued": false})
    );
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/series/5");
    assert!(
        request
            .query
            .contains(&("deleteFiles".into(), "false".into())),
        "{:?}",
        request.query
    );
}

#[test]
fn queue_remove_bulk_prints_csv_receipt() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/queue/bulk", empty_ok());

    let stdout = run_against(
        &memory,
        &["--output", "csv", "queue", "bulk-delete", "--ids", "3,4"],
    );
    assert_eq!(
        stdout,
        "Operation,Queue Item ID,Count,Queued\nbulk-delete,3,2,false\nbulk-delete,4,2,false\n"
    );
    assert_eq!(sent(&memory), ["DELETE /api/v3/queue/bulk"]);
    assert_eq!(json_body(&only_request(&memory))["ids"], json!([3, 4]));
}

/// A blocklist record for `id`, for the episode with ID `episode_id` that
/// is season 1 episode `episode`, grabbed over `protocol`.
fn blocklist_record(id: i32, episode_id: i32, episode: &str, protocol: &str) -> serde_json::Value {
    json!({
        "id": id,
        "seriesId": 3,
        "episodeIds": [episode_id],
        "sourceTitle": format!("Show.S01E{episode}.720p.HDTV.x264-GRP"),
        "date": format!("2026-10-{episode}T12:00:00Z"),
        "protocol": protocol,
        "indexer": "Indexer",
        "message": "Manually marked as failed"
    })
}

#[test]
fn blocklist_clear_prints_id_less_json_receipt() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/blocklist",
        200,
        json!({
            "page": 1,
            "pageSize": 250,
            "sortKey": "date",
            "sortDirection": "descending",
            "totalRecords": 2,
            "records": [
                blocklist_record(11, 101, "01", "torrent"),
                blocklist_record(12, 102, "02", "usenet")
            ]
        }),
    );
    memory.respond_with(Method::DELETE, "/api/v3/blocklist/bulk", empty_ok());

    let stdout = run_against(&memory, &["--output", "json", "blocklist", "clear"]);
    let receipt: serde_json::Value = serde_json::from_str(&stdout).expect("receipt is JSON");
    assert_eq!(
        receipt,
        json!({"operation": "clear", "count": 2, "queued": false})
    );
    assert_eq!(
        sent(&memory),
        ["GET /api/v3/blocklist", "DELETE /api/v3/blocklist/bulk"]
    );
    let requests = memory.requests();
    assert!(
        requests[0].query.contains(&("page".into(), "1".into())),
        "{:?}",
        requests[0].query
    );
    assert_eq!(json_body(&requests[1]), &json!({ "ids": [11, 12] }));
}

#[test]
fn releases_grab_prints_json_receipt() {
    let memory = memory();
    // Sonarr echoes the request body back, as `release_grab` requires.
    memory.respond(
        Method::POST,
        "/api/v3/release",
        200,
        json!({
            "guid": "abc-123",
            "qualityWeight": 0,
            "age": 0,
            "ageHours": 0.0,
            "ageMinutes": 0.0,
            "size": 0,
            "indexerId": 4,
            "fullSeason": false,
            "sceneSource": false,
            "seasonNumber": 0,
            "approved": false,
            "temporarilyRejected": false,
            "rejected": false,
            "tvdbId": 0,
            "tvRageId": 0,
            "downloadAllowed": false,
            "releaseWeight": 0,
            "customFormatScore": 0,
            "protocol": "unknown",
            "indexerFlags": 0
        }),
    );

    let stdout = run_against(
        &memory,
        &[
            "--output",
            "json",
            "releases",
            "grab",
            "--guid",
            "abc-123",
            "--indexer-id",
            "4",
        ],
    );
    let receipt: serde_json::Value = serde_json::from_str(&stdout).expect("receipt is JSON");
    assert_eq!(
        receipt,
        json!({"operation": "grab", "guid": "abc-123", "indexerId": 4, "queued": false})
    );
    assert_eq!(sent(&memory), ["POST /api/v3/release"]);
    let request = only_request(&memory);
    let body = json_body(&request);
    assert_eq!(body["guid"], "abc-123");
    assert_eq!(body["indexerId"], 4);
}

#[test]
fn help_lists_parse() {
    sonarr()
        .args(["releases", "--help"])
        .assert()
        .success()
        .stdout(is_match(r"(?m)^\s+parse\b").unwrap());
}

#[test]
fn parse_rejects_blank_title_before_configuration_access() {
    for blank in ["", "   "] {
        sonarr()
            .args(["releases", "parse", blank])
            .assert()
            .code(2)
            .stderr(
                contains(format!("invalid value '{blank}' for '<TITLE>'"))
                    .and(contains("release title must not be blank"))
                    .and(contains("no API key configured").not()),
            );
    }
}

#[test]
fn commands_run_rejects_blank_name_before_configuration_access() {
    for blank in ["", "  "] {
        sonarr()
            .args(["commands", "run", blank])
            .assert()
            .code(2)
            .stderr(
                contains(format!("invalid value '{blank}' for '<NAME>'"))
                    .and(contains("command name must not be blank"))
                    .and(contains("no API key configured").not()),
            );
    }
}

/// Every paged subcommand, as the args that reach it.
const PAGED_COMMANDS: &[&[&str]] = &[
    &["history", "list"],
    &["exclusions", "list"],
    &["blocklist", "list"],
    &["queue", "list"],
    &["wanted", "missing"],
    &["wanted", "cutoff"],
    &["logs", "list"],
];

#[test]
fn paged_commands_reject_page_and_page_size_below_one_before_configuration_access() {
    for command in PAGED_COMMANDS {
        for flag in ["--page", "--page-size"] {
            for value in ["0", "-1"] {
                // `--flag=value`, so clap reads `-1` as the value rather than a flag.
                let assignment = format!("{flag}={value}");
                let mut args = command.to_vec();
                args.push(&assignment);
                sonarr().args(&args).assert().code(2).stderr(
                    contains(format!("invalid value '{value}' for '{flag} <"))
                        .and(contains("is not in 1.."))
                        .and(contains("no API key configured").not()),
                );
            }
        }
    }
}

#[test]
fn paged_commands_accept_page_and_page_size_of_one() {
    for command in PAGED_COMMANDS {
        let mut args = command.to_vec();
        args.extend(["--page", "1", "--page-size", "1"]);
        sonarr()
            .args(&args)
            .assert()
            .failure()
            .stderr(contains("no API key configured"));
    }
}

#[test]
fn paged_commands_help_shows_the_bounds() {
    for command in PAGED_COMMANDS {
        let mut args = command.to_vec();
        args.push("--help");
        sonarr().args(&args).assert().success().stdout(
            contains("1-based page number")
                .and(contains("Records per page, from 1 through 1000"))
                .and(contains("[default: 50]")),
        );
    }
}

#[test]
fn parse_prints_full_resource_as_json() {
    let title = "The.Expanse.S03E05.1080p.AMZN.WEB-DL.DDP5.1.H.264-NTb";
    let body = json!({
        "title": title,
        "parsedEpisodeInfo": {
            "releaseTitle": title,
            "seriesTitle": "The Expanse",
            "seasonNumber": 3,
            "episodeNumbers": [5],
            "releaseGroup": "NTb",
            "releaseType": "singleEpisode"
        },
        "series": {"id": 12, "title": "The Expanse", "tvdbId": 280_619},
        "customFormatScore": 1700
    });
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/parse", 200, body.clone());

    let stdout = run_against(
        &memory,
        &[
            "--output",
            "json",
            "releases",
            "parse",
            title,
            "--path",
            "/downloads/ep.mkv",
        ],
    );
    let printed: serde_json::Value = serde_json::from_str(&stdout).expect("output is JSON");
    assert_eq!(printed, body);
    assert_eq!(sent(&memory), ["GET /api/v3/parse"]);
    let query = only_request(&memory).query;
    for pair in [("title", title), ("path", "/downloads/ep.mkv")] {
        assert!(
            query.contains(&(pair.0.into(), pair.1.into())),
            "{pair:?} missing from {query:?}"
        );
    }
}

#[test]
fn old_import_manual_list_is_a_usage_error() {
    sonarr()
        .args(["import", "manual", "list"])
        .assert()
        .code(2)
        .stderr(contains("unrecognized subcommand 'import'"));
}

#[test]
fn import_manual_help_lists_list_reprocess_and_commit() {
    sonarr()
        .args(["manual-import", "--help"])
        .assert()
        .success()
        .stdout(
            is_match(r"(?m)^\s+list\b")
                .unwrap()
                .and(is_match(r"(?m)^\s+reprocess\b").unwrap())
                .and(is_match(r"(?m)^\s+commit\b").unwrap()),
        );
}

#[test]
fn import_manual_commit_without_import_mode_is_a_usage_error() {
    sonarr()
        .args(["manual-import", "commit", "--file", "-"])
        .write_stdin("[]")
        .assert()
        .code(2)
        .stderr(
            contains("the following required arguments were not provided")
                .and(contains("--import-mode"))
                .and(contains("no API key configured").not()),
        );
}

#[test]
fn import_manual_commit_malformed_json_fails_before_configuration_access() {
    // No API key is configured, so reading configuration first would fail
    // with "no API key configured" instead of the parse error.
    sonarr()
        .args([
            "manual-import",
            "commit",
            "--file",
            "-",
            "--import-mode",
            "move",
        ])
        .write_stdin(r#"[{"path": "/downloads/Show.S01E01.mkv", "series": {"id": 12"#)
        .assert()
        .failure()
        .stderr(
            contains("invalid manual-import items JSON")
                .and(contains("no API key configured").not()),
        );
}

/// A candidate as `manual-import list -o json` prints it: a `series` object
/// and `episodes`, but no `seriesId` or `episodeIds`.
fn manual_import_candidate() -> serde_json::Value {
    json!({
        "id": 1,
        "path": "/downloads/Show.S01E01E02.1080p/Show.S01E01E02.1080p.mkv",
        "relativePath": "Show.S01E01E02.1080p.mkv",
        "folderName": "Show.S01E01E02.1080p",
        "name": "Show.S01E01E02.1080p",
        "size": 1_500_000_000_i64,
        "series": {"id": 12, "title": "Show", "tvdbId": 349_232},
        "seasonNumber": 1,
        "episodes": [
            {"id": 101, "seriesId": 12, "seasonNumber": 1, "episodeNumber": 1},
            {"id": 102, "seriesId": 12, "seasonNumber": 1, "episodeNumber": 2}
        ],
        "releaseGroup": "GRP",
        "languages": [{"id": 1, "name": "English"}],
        "downloadId": "SABnzbd_nzo_abc123",
        "rejections": [{"reason": "Not an upgrade for existing episode file(s)", "type": "permanent"}]
    })
}

#[test]
fn import_manual_commit_maps_candidate_json_and_prints_the_queued_command() {
    let json = json!([manual_import_candidate()]).to_string();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("items.json");
    std::fs::write(&file, &json).unwrap();
    for (source, stdin) in [(file.to_str().unwrap(), ""), ("-", json.as_str())] {
        let memory = memory();
        memory.respond(
            Method::POST,
            "/api/v3/command",
            201,
            json!({
                "id": 51,
                "name": "ManualImport",
                "commandName": "Manual Import",
                "priority": "high",
                "status": "queued",
                "queued": "2026-10-20T10:00:00Z",
                "trigger": "manual"
            }),
        );

        let assert = sonarr()
            .against(&memory)
            .args([
                "--output",
                "json",
                "manual-import",
                "commit",
                "--file",
                source,
                "--import-mode",
                "move",
            ])
            .write_stdin(stdin)
            .assert()
            .code(4)
            .stderr(diff(
                "sonarr: Sonarr queued command 51; follow it with `sonarr commands get 51`\n",
            ));
        let printed: serde_json::Value =
            serde_json::from_str(&assert.get_output().out).expect("output is JSON");
        assert_eq!(
            printed,
            json!({"operation": "commit", "commandIds": [51], "count": 1, "queued": true})
        );
        assert_eq!(sent(&memory), ["POST /api/v3/command"]);
        assert_eq!(
            json_body(&only_request(&memory)),
            &json!({
                "name": "ManualImport",
                "files": [{
                    "path": "/downloads/Show.S01E01E02.1080p/Show.S01E01E02.1080p.mkv",
                    "folderName": "Show.S01E01E02.1080p",
                    "seriesId": 12,
                    "episodeIds": [101, 102],
                    "languages": [{"id": 1, "name": "English"}],
                    "releaseGroup": "GRP",
                    "downloadId": "SABnzbd_nzo_abc123"
                }],
                "importMode": "move"
            })
        );
    }
}

/// Both trailing hints must follow the table, pinning the manual-import flush.
fn assert_import_manual_commit_table_before_hint(id: Option<i32>, hint: &str) {
    let mut queued = json!({
        "name": "ManualImport",
        "commandName": "Manual Import",
        "priority": "high",
        "status": "queued",
        "queued": "2026-10-20T10:00:00Z",
        "trigger": "manual"
    });
    if let (Some(id), Some(object)) = (id, queued.as_object_mut()) {
        object.insert("id".into(), id.into());
    }
    let memory = memory();
    memory.respond(Method::POST, "/api/v3/command", 201, queued);

    let (code, text) = sonarr()
        .against(&memory)
        .args([
            "--output",
            "table",
            "manual-import",
            "commit",
            "--file",
            "-",
            "--import-mode",
            "copy",
        ])
        .write_stdin(json!([manual_import_candidate()]).to_string())
        .combined();
    assert_eq!(code, ExitCode::from(4), "output {text:?}");
    let table_at = text.find("Command ID");
    let hint_at = text.find(hint);
    assert!(
        table_at.is_some() && hint_at.is_some() && table_at < hint_at,
        "table must precede stderr hint: output {text:?}"
    );
    assert_eq!(sent(&memory), ["POST /api/v3/command"]);
}

/// The flush must precede the stderr hint that follows a queued command by ID.
#[test]
fn import_manual_commit_prints_the_table_before_the_command_id_hint() {
    assert_import_manual_commit_table_before_hint(
        Some(51),
        "Sonarr queued command 51; follow it with `sonarr commands get 51`",
    );
}

/// The flush must also precede the fallback stderr hint when no ID is returned.
#[test]
fn import_manual_commit_prints_the_table_before_the_command_list_hint() {
    assert_import_manual_commit_table_before_hint(
        None,
        "Sonarr queued the work; follow it with `sonarr commands list`",
    );
}

#[test]
fn import_manual_reprocess_prints_items_with_rejections_and_claims_no_import() {
    let items = json!([{
        "id": 1,
        "path": "/downloads/Show.S01E01.1080p/Show.S01E01.1080p.mkv",
        "seriesId": 12,
        "episodeIds": [101]
    }]);
    let reprocessed = json!([{
        "id": 1,
        "path": "/downloads/Show.S01E01.1080p/Show.S01E01.1080p.mkv",
        "seriesId": 12,
        "seasonNumber": 1,
        "episodes": [{"id": 101, "seriesId": 12, "seasonNumber": 1, "episodeNumber": 1}],
        "episodeIds": null,
        "quality": {"quality": {"id": 3, "name": "WEBDL-1080p"}},
        "languages": [{"id": 1, "name": "English"}],
        "releaseGroup": "GRP",
        "rejections": [{"reason": "Not an upgrade for existing episode file(s)", "type": "permanent"}]
    }]);
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/manualimport",
        200,
        reprocessed.clone(),
    );

    for output in ["table", "json"] {
        let assert = sonarr()
            .against(&memory)
            .args(["--output", output, "manual-import", "reprocess", "-"])
            .write_stdin(items.to_string())
            .assert()
            .success();
        let stdout = &assert.get_output().out;
        let stderr = &assert.get_output().err;
        for text in [stdout, stderr] {
            for claim in ["Submitted", "submitted", "queued", "Imported"] {
                assert!(
                    !text.contains(claim),
                    "{output} output claims {claim:?}: {text}"
                );
            }
        }
        if output == "json" {
            let printed: serde_json::Value = serde_json::from_str(stdout).expect("output is JSON");
            // The explicit `"episodeIds": null` reads as absent, so it is not printed.
            let mut expected = reprocessed.clone();
            expected[0]
                .as_object_mut()
                .expect("item is an object")
                .remove("episodeIds");
            assert_eq!(printed, expected);
        } else {
            assert!(stdout.contains("Not an upgrade for existing episode file(s)"));
            assert!(stdout.contains("S01E01"));
            assert!(stdout.contains("WEBDL-1080p"));
        }
    }
    assert_eq!(
        sent(&memory),
        ["POST /api/v3/manualimport", "POST /api/v3/manualimport"]
    );
    for request in memory.requests() {
        assert_eq!(json_body(&request), &items);
    }
}

#[test]
fn import_manual_list_sends_filters_and_prints_candidates() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/manualimport",
        200,
        json!([manual_import_candidate()]),
    );

    let stdout = run_against(
        &memory,
        &[
            "manual-import",
            "list",
            "--download-id",
            "SABnzbd_nzo_abc123",
            "--filter-existing-files",
            "false",
        ],
    );
    for expected in [
        "Show.S01E01E02.1080p.mkv",
        "Show",
        "S01E01, S01E02",
        "English",
        "GRP",
        "Not an upgrade for existing episode file(s)",
    ] {
        assert!(stdout.contains(expected), "missing {expected:?}: {stdout}");
    }
    assert_eq!(sent(&memory), ["GET /api/v3/manualimport"]);
    let query = only_request(&memory).query;
    assert!(
        query.contains(&("downloadId".into(), "SABnzbd_nzo_abc123".into()))
            && query.contains(&("filterExistingFiles".into(), "false".into())),
        "{query:?}"
    );
    for absent in ["folder", "seriesId", "seasonNumber"] {
        assert!(
            query.iter().all(|(key, _)| key != absent),
            "{absent} sent in {query:?}"
        );
    }
}

#[test]
fn indexers_test_prints_invalid_result_as_json() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/{kind}/{id}",
        200,
        json!({
            "id": 1,
            "name": "NZBgeek",
            "implementation": "Newznab",
            "implementationName": "Newznab",
            "configContract": "NewznabSettings",
            "protocol": "usenet",
            "enableRss": true,
            "enableAutomaticSearch": true,
            "enableInteractiveSearch": true,
            "priority": 25,
            "fields": [
                {"order": 0, "name": "baseUrl", "label": "URL", "value": "https://api.nzbgeek.info"},
                {"order": 2, "name": "apiKey", "label": "API Key", "value": "bad-key"}
            ],
            "tags": []
        }),
    );
    memory.respond(
        Method::POST,
        "/api/v3/{kind}/test",
        400,
        json!([
            {"propertyName": "ApiKey", "errorMessage": "Invalid API Key", "severity": "error"},
            {"propertyName": "TvCategory", "errorMessage": "Category does not exist", "severity": "warning", "isWarning": true}
        ]),
    );

    let (stdout, stderr) =
        run_against_code(&memory, &["--output", "json", "indexers", "test", "1"], 3);
    assert_eq!(stderr, "sonarr: indexer 1 failed its test\n");
    // Exact bytes, so a change to the values or the serialized key order fails.
    assert_eq!(
        stdout,
        concat!(
            "{\n",
            "  \"isValid\": false,\n",
            "  \"validationFailures\": [\n",
            "    {\n",
            "      \"errorMessage\": \"Invalid API Key\",\n",
            "      \"isWarning\": false,\n",
            "      \"propertyName\": \"ApiKey\",\n",
            "      \"severity\": \"error\"\n",
            "    },\n",
            "    {\n",
            "      \"errorMessage\": \"Category does not exist\",\n",
            "      \"isWarning\": true,\n",
            "      \"propertyName\": \"TvCategory\",\n",
            "      \"severity\": \"warning\"\n",
            "    }\n",
            "  ]\n",
            "}\n",
        )
    );
    assert_eq!(
        sent(&memory),
        ["GET /api/v3/indexer/1", "POST /api/v3/indexer/test"]
    );
}

#[test]
fn download_clients_test_all_prints_csv() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/{kind}/testall",
        400,
        json!([
            {"id": 1, "isValid": true, "validationFailures": []},
            {"id": 2, "isValid": false, "validationFailures": [
                {"propertyName": "host", "errorMessage": "Unable to connect to qBittorrent", "severity": "error"}
            ]}
        ]),
    );
    memory.respond(
        Method::GET,
        "/api/v3/{kind}",
        200,
        json!([
            {"id": 1, "name": "SABnzbd"},
            {"id": 2, "name": "qBittorrent"}
        ]),
    );

    let (stdout, stderr) = run_against_code(
        &memory,
        &["--output", "csv", "download-clients", "test-all"],
        3,
    );
    assert_eq!(stderr, "sonarr: 1 of 2 download client tests failed\n");
    assert_eq!(
        stdout,
        "ID,Name,Valid,Failures\n1,SABnzbd,true,0\n2,qBittorrent,false,1\n"
    );
    let mut requests = sent(&memory);
    requests.sort();
    assert_eq!(
        requests,
        [
            "GET /api/v3/downloadclient",
            "POST /api/v3/downloadclient/testall"
        ]
    );
}

#[test]
fn commands_help_lists_run() {
    sonarr()
        .args(["commands", "--help"])
        .assert()
        .success()
        .stdout(is_match(r"(?m)^\s+run\b").unwrap());
}

#[test]
fn commands_run_rejects_malformed_body_before_configuration_access() {
    run_unconfigured(&["commands", "run", "Backup", "--body", r#"{"path":"#])
        .failure()
        .code(2)
        .stderr(
            contains("for '--body <BODY>'")
                .and(contains("not valid JSON"))
                .and(contains("no API key configured").not()),
        );
}

#[test]
fn commands_run_rejects_non_object_body_before_configuration_access() {
    for body in ["[1,2]", r#""/x""#, "3", "null"] {
        run_unconfigured(&["commands", "run", "Backup", "--body", body])
            .failure()
            .code(2)
            .stderr(
                contains(format!("invalid value '{body}' for '--body <BODY>'"))
                    .and(contains("must be a JSON object"))
                    .and(contains("no API key configured").not()),
            );
    }
}

/// A queued `CommandResource` as Sonarr returns it with its 201.
fn queued_command(id: i32, name: &str) -> serde_json::Value {
    json!({
        "id": id,
        "name": name,
        "commandName": name,
        "priority": "normal",
        "status": "queued",
        "result": "unknown",
        "queued": "2026-10-21T10:00:00Z",
        "trigger": "manual"
    })
}

#[test]
fn commands_run_sends_only_the_name_without_a_body() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/command",
        201,
        queued_command(61, "Backup"),
    );

    let (stdout, stderr) = run_against_code(&memory, &["commands", "run", "Backup"], 4);
    assert!(
        is_match(r"(?m)^\|\s*run\s*\|\s*61\s*\|\s*1\s*\|\s*Yes\s*\|$")
            .unwrap()
            .eval(&stdout),
        "{stdout}"
    );
    assert_eq!(
        stderr,
        "sonarr: Sonarr queued command 61; follow it with `sonarr commands get 61`\n"
    );
    assert_eq!(sent(&memory), ["POST /api/v3/command"]);
    assert_eq!(
        json_body(&only_request(&memory)),
        &json!({"name": "Backup"})
    );
}

#[test]
fn commands_run_sends_body_fields_next_to_the_name() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/command",
        201,
        queued_command(62, "DownloadedEpisodesScan"),
    );

    let (stdout, _stderr) = run_against_code(
        &memory,
        &[
            "--output",
            "json",
            "commands",
            "run",
            "DownloadedEpisodesScan",
            "--body",
            r#"{"path":"/x"}"#,
        ],
        4,
    );
    let printed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(
        printed,
        json!({"operation": "run", "commandIds": [62], "count": 1, "queued": true})
    );
    assert_eq!(sent(&memory), ["POST /api/v3/command"]);
    assert_eq!(
        json_body(&only_request(&memory)),
        &json!({"name": "DownloadedEpisodesScan", "path": "/x"})
    );
}

/// An `EpisodeFileResource` as Sonarr returns it from `GET /episodefile`.
fn episode_file(id: i32, series_id: i32, relative_path: &str) -> serde_json::Value {
    json!({
        "id": id,
        "seriesId": series_id,
        "seasonNumber": 1,
        "relativePath": relative_path,
        "path": format!("/tv/Series {series_id}/{relative_path}"),
        "size": 1_563_801_324_i64,
        "dateAdded": "2026-10-01T12:00:00Z",
        "releaseGroup": "NTb",
        "languages": [{"id": 1, "name": "English"}],
        "quality": {
            "quality": {"id": 3, "name": "WEBDL-1080p", "source": "web", "resolution": 1080},
            "revision": {"version": 1, "real": 0, "isRepack": false}
        },
        "customFormats": [],
        "customFormatScore": 0,
        "indexerFlags": 0,
        "releaseType": "singleEpisode",
        "qualityCutoffNotMet": false
    })
}

#[test]
fn episode_files_help_lists_edit_operations() {
    sonarr()
        .args(["episode-files", "--help"])
        .assert()
        .success()
        .stdout(
            is_match(r"(?m)^\s+update\b")
                .unwrap()
                .and(is_match(r"(?m)^\s+bulk-edit\b").unwrap())
                .and(is_match(r"(?m)^\s+bulk-delete\b").unwrap()),
        );
}

#[test]
fn episode_files_update_help_names_the_written_fields_and_bulk_update() {
    sonarr()
        .args(["episode-files", "update", "--help"])
        .assert()
        .success()
        .stdout(
            contains("sonarr --output json episode-files get <ID>")
                .and(contains("Edit the JSON object"))
                .and(contains("pass it directly to `update`"))
                .and(contains("`quality` always"))
                .and(contains("`releaseGroup`"))
                .and(contains("`sceneName`"))
                .and(contains("use `bulk-edit`")),
        );
}

#[test]
fn episode_files_bulk_delete_without_ids_or_with_a_zero_id_is_rejected_before_configuration_access()
{
    assert_usage_error_before_configuration_access(&["episode-files", "bulk-delete"], "--ids");
    assert_usage_error_before_configuration_access(
        &["episode-files", "bulk-delete", "--ids", "4,0"],
        "--ids",
    );
}

/// Asserts `memory` saw three bulk deletes of episode files 101 and 102,
/// each looking the files up first.
fn assert_three_bulk_deletes_of_101_and_102(memory: &InMemory) {
    let lookup_then_delete = ["GET /api/v3/episodefile", "DELETE /api/v3/episodefile/bulk"];
    assert_eq!(sent(memory), lookup_then_delete.repeat(3));
    for request in memory.requests() {
        if request.method == Method::GET {
            for id in ["101", "102"] {
                assert!(
                    request
                        .query
                        .contains(&("episodeFileIds".into(), id.into())),
                    "{:?}",
                    request.query
                );
            }
        } else {
            assert_eq!(json_body(&request), &json!({"episodeFileIds": [101, 102]}));
        }
    }
}

#[test]
fn episode_files_bulk_delete_prints_the_receipt_as_json_csv_and_table() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/episodefile",
        200,
        json!([
            episode_file(101, 1, "Season 01/Show - S01E01.mkv"),
            episode_file(102, 1, "Season 01/Show - S01E02.mkv")
        ]),
    );
    memory.respond_with(Method::DELETE, "/api/v3/episodefile/bulk", empty_ok());

    let args = |output| {
        [
            "--output",
            output,
            "episode-files",
            "bulk-delete",
            "--ids",
            "101,102",
        ]
    };
    let printed: serde_json::Value =
        serde_json::from_str(&run_against(&memory, &args("json"))).expect("receipt is JSON");
    assert_eq!(
        printed,
        json!({"operation": "bulk-delete", "episodeFileIds": [101, 102], "count": 2, "queued": false})
    );
    assert_eq!(
        run_against(&memory, &args("csv")),
        "Operation,Episode File ID,Count,Queued\nbulk-delete,101,2,false\nbulk-delete,102,2,false\n"
    );
    let table = run_against(&memory, &args("table"));
    assert!(
        is_match(r"(?m)^\|\s*Operation\s*\|\s*Episode File ID\s*\|\s*Count\s*\|\s*Queued\s*\|$")
            .unwrap()
            .eval(&table),
        "{table}"
    );
    for id in ["101", "102"] {
        let row = format!(r"(?m)^\|\s*bulk-delete\s*\|\s*{id}\s*\|\s*2\s*\|\s*No\s*\|$");
        assert!(is_match(row).unwrap().eval(&table), "{table}");
    }
    assert_three_bulk_deletes_of_101_and_102(&memory);
}

#[test]
fn episode_files_update_puts_the_document_and_prints_it_like_get() {
    let memory = memory();
    let mut edited = episode_file(101, 1, "Season 01/Show - S01E01.mkv");
    edited["releaseGroup"] = "FLUX".into();
    memory.respond(Method::PUT, "/api/v3/episodefile/{id}", 202, edited.clone());

    sonarr()
        .against(&memory)
        .args(["--output", "csv", "episode-files", "update", "-"])
        .write_stdin(edited.to_string())
        .assert()
        .success()
        .stdout(diff(
            "ID,Season,RelativePath,Size,ReleaseGroup\n\
             101,1,Season 01/Show - S01E01.mkv,1563801324,FLUX\n",
        ));
    assert_eq!(sent(&memory), ["PUT /api/v3/episodefile/101"]);
    let request = only_request(&memory);
    let body = json_body(&request);
    assert_eq!(body["id"], 101);
    assert_eq!(body["releaseGroup"], "FLUX");
}

#[test]
fn episode_files_update_and_bulk_update_malformed_stdin_fail_before_any_request() {
    let memory = memory();
    memory.respond(Method::PUT, "/api/v3/episodefile/{id}", 202, json!({}));
    memory.respond(Method::PUT, "/api/v3/episodefile/bulk", 202, json!([]));

    for (command, input, expected) in [
        (
            "update",
            r#"{"id": 101, "quality": "#,
            "invalid episode file JSON",
        ),
        (
            "bulk-edit",
            r#"[{"id": 101, "releaseGroup": "#,
            "invalid episode files JSON array",
        ),
        (
            "bulk-edit",
            r#"{"id": 101}"#,
            "invalid episode files JSON array",
        ),
    ] {
        sonarr()
            .against(&memory)
            .args(["episode-files", command, "-"])
            .write_stdin(input)
            .assert()
            .failure()
            .stderr(contains(expected));
    }
    assert_eq!(memory.requests(), []);
}

#[test]
fn episode_files_bulk_update_sends_the_sparse_array_and_prints_it_like_list() {
    let memory = memory();
    let sparse = json!([
        {"id": 101, "releaseGroup": "FLUX"},
        {"id": 205, "releaseGroup": "FLUX"}
    ]);
    let mut first = episode_file(101, 1, "Season 01/Show - S01E01.mkv");
    first["releaseGroup"] = "FLUX".into();
    let mut second = episode_file(205, 2, "Season 01/Other - S01E01.mkv");
    second["releaseGroup"] = "FLUX".into();
    memory.respond(
        Method::PUT,
        "/api/v3/episodefile/bulk",
        202,
        json!([first, second]),
    );

    sonarr()
        .against(&memory)
        .args(["--output", "csv", "episode-files", "bulk-edit", "-"])
        .write_stdin(sparse.to_string())
        .assert()
        .success()
        .stdout(diff(
            "ID,Season,RelativePath,Size,ReleaseGroup\n\
             101,1,Season 01/Show - S01E01.mkv,1563801324,FLUX\n\
             205,1,Season 01/Other - S01E01.mkv,1563801324,FLUX\n",
        ));
    assert_eq!(sent(&memory), ["PUT /api/v3/episodefile/bulk"]);
    assert_eq!(json_body(&only_request(&memory)), &sparse);
}

#[test]
fn episode_files_get_output_round_trips_through_update() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/episodefile/{id}",
        200,
        episode_file(101, 1, "Season 01/Show - S01E01.mkv"),
    );

    let file: serde_json::Value = serde_json::from_str(&run_against(
        &memory,
        &["--output", "json", "episode-files", "get", "101"],
    ))
    .expect("get prints JSON");
    assert!(file.is_object(), "get must print a JSON object, got {file}");

    memory.respond(Method::PUT, "/api/v3/episodefile/{id}", 202, file.clone());

    sonarr()
        .against(&memory)
        .args(["--output", "json", "episode-files", "update", "-"])
        .write_stdin(file.to_string())
        .assert()
        .success();
    assert_eq!(
        sent(&memory),
        ["GET /api/v3/episodefile/101", "PUT /api/v3/episodefile/101"]
    );
    assert_eq!(json_body(&memory.requests()[1]), &file);
}
