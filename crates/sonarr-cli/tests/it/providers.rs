//! Rename preview, settings, provider create/update/bulk/test commands,
//! quality definitions, custom-format and series bulk edits, and paged JSON
//! output.

use predicates::prelude::PredicateBooleanExt;
use predicates::str::{contains, diff, is_match};
use serde_json::json;
use sonarr_core::Method;
use sonarr_core::testing::{Canned, InMemory};

use crate::common::memory;
use crate::common::{
    IMPORT_LIST_SECRET, INDEXER_SECRET, NOTIFICATION_SECRET,
    assert_usage_error_before_configuration_access, import_list_with_secret, indexer_with_secret,
    json_body, notification_with_secret, only_request, run_against, sent, sonarr,
};

#[test]
fn series_help_lists_rename_preview() {
    sonarr()
        .args(["series", "--help"])
        .assert()
        .success()
        .stdout(contains("rename-preview"));
}

#[test]
fn series_rename_preview_zero_id_is_rejected_before_configuration_access() {
    sonarr()
        .args(["series", "rename-preview", "--series-id", "0"])
        .assert()
        .code(2)
        .stderr(
            contains("invalid value '0' for '--series-id <SERIES_ID>'")
                .and(contains("no API key configured").not()),
        );
}

#[test]
fn series_rename_preview_table_lists_existing_and_new_paths() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/rename",
        200,
        json!([{
            "seriesId": 7,
            "seasonNumber": 0,
            "episodeNumbers": [1],
            "episodeFileId": 640,
            "existingPath": "Specials/the.expanse.s00e01.mkv",
            "newPath": "Specials/The Expanse - S00E01 - Behind the Scenes [WEBDL-1080p].mkv"
        }]),
    );

    let stdout = run_against(
        &memory,
        &[
            "series",
            "rename-preview",
            "--series-id",
            "7",
            "--season",
            "0",
        ],
    );
    assert!(stdout.contains("Existing Path"), "stdout:\n{stdout}");
    assert!(stdout.contains("640"), "stdout:\n{stdout}");
    assert!(
        stdout.contains("Specials/the.expanse.s00e01.mkv"),
        "stdout:\n{stdout}"
    );
    assert!(
        stdout.contains("Specials/The Expanse - S00E01 - Behind the Scenes [WEBDL-1080p].mkv"),
        "stdout:\n{stdout}"
    );
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/rename");
    assert_eq!(
        request.query,
        [
            ("seriesId".to_owned(), "7".to_owned()),
            ("seasonNumber".to_owned(), "0".to_owned())
        ]
    );
}

#[test]
fn series_rename_preview_table_reports_nothing_to_rename() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/rename", 200, json!([]));

    let stdout = run_against(&memory, &["series", "rename-preview", "--series-id", "7"]);
    assert_eq!(stdout, "No files to rename.\n");
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/rename");
    assert_eq!(request.query, [("seriesId".to_owned(), "7".to_owned())]);
}

#[test]
fn series_rename_preview_json_prints_raw_list() {
    let memory = memory();
    let body = json!([{
        "seriesId": 7,
        "seasonNumber": 2,
        "episodeNumbers": [5],
        "episodeFileId": 513,
        "existingPath": "Season 02/the.expanse.205.mkv",
        "newPath": "Season 02/The Expanse - S02E05 - Home [WEBDL-1080p].mkv"
    }]);
    memory.respond(Method::GET, "/api/v3/rename", 200, body.clone());

    let stdout = run_against(
        &memory,
        &[
            "--output",
            "json",
            "series",
            "rename-preview",
            "--series-id",
            "7",
            "--season",
            "2",
        ],
    );
    let printed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(printed, body);
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/rename");
    assert_eq!(
        request.query,
        [
            ("seriesId".to_owned(), "7".to_owned()),
            ("seasonNumber".to_owned(), "2".to_owned())
        ]
    );
}

#[test]
fn series_rename_preview_404_reports_not_found() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/rename",
        404,
        json!({"message": "NotFound"}),
    );

    sonarr()
        .against(&memory)
        .args(["series", "rename-preview", "--series-id", "999"])
        .assert()
        .failure()
        .stderr(contains("Series 999 not found."));
}

#[test]
fn tags_help_lists_detail_and_update_operations() {
    sonarr().args(["tags", "--help"]).assert().success().stdout(
        contains("details")
            .and(contains("detail"))
            .and(contains("update")),
    );
}

#[test]
fn settings_help_lists_actions() {
    sonarr()
        .args(["settings", "--help"])
        .assert()
        .success()
        .stdout(
            contains("get")
                .and(contains("update"))
                .and(contains("naming-examples")),
        );
    sonarr()
        .args(["settings", "get", "--help"])
        .assert()
        .success()
        .stdout(contains("naming").and(contains("media-management")));
}

/// An `InMemory` Sonarr answering `GET /api/v3/config/naming/examples`.
fn naming_examples() -> InMemory {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/config/naming/examples",
        200,
        json!({
            "singleEpisodeExample": "Show - S01E02.mkv",
            "seriesFolderExample": "Show",
        }),
    );
    memory
}

#[test]
fn config_naming_examples_table_shows_rendered_filename() {
    let memory = naming_examples();

    sonarr()
        .against(&memory)
        .args(["settings", "naming-examples"])
        .assert()
        .success()
        .stdout(contains("Single Episode Example").and(contains("Show - S01E02.mkv")));
    assert_eq!(sent(&memory), ["GET /api/v3/config/naming/examples"]);
}

#[test]
fn config_naming_examples_json_prints_rendered_filename() {
    let memory = naming_examples();

    sonarr()
        .against(&memory)
        .args(["--output", "json", "settings", "naming-examples"])
        .assert()
        .success()
        .stdout(contains("\"singleEpisodeExample\": \"Show - S01E02.mkv\""));
    assert_eq!(sent(&memory), ["GET /api/v3/config/naming/examples"]);
}

#[test]
fn bulk_edit_noop_is_rejected_before_configuration_access() {
    sonarr()
        .args(["series", "bulk-edit", "--ids", "1"])
        .assert()
        .code(2)
        .stderr(
            contains("the following required arguments were not provided")
                .and(contains("--monitored <MONITORED>"))
                .and(contains("no API key configured").not()),
        );
}

#[test]
fn bulk_edit_mismatched_tags_are_rejected_before_configuration_access() {
    sonarr()
        .args(["series", "bulk-edit", "--ids", "1", "--tag", "2"])
        .assert()
        .code(2)
        .stderr(
            contains("the following required arguments were not provided")
                .and(contains("--apply-tags <APPLY_TAGS>"))
                .and(contains("no API key configured").not()),
        );
}

#[test]
fn download_clients_test_all_reports_results_when_sonarr_answers_400() {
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

    sonarr()
        .against(&memory)
        .args(["download-clients", "test-all"])
        .assert()
        .code(3)
        .stdout(contains("SABnzbd").and(contains("qBittorrent")))
        .stderr(diff("sonarr: 1 of 2 download client tests failed\n"));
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
fn indexers_and_download_clients_help_lists_delete() {
    for noun in ["indexers", "download-clients"] {
        sonarr()
            .args([noun, "--help"])
            .assert()
            .success()
            .stdout(contains("delete"));
        sonarr()
            .args([noun, "delete", "--help"])
            .assert()
            .success()
            .stdout(contains("<ID>"));
    }
}

#[test]
fn indexers_delete_issues_delete_and_prints_receipt() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/{kind}/{id}", Canned::text(200, ""));

    sonarr()
        .against(&memory)
        .args(["indexers", "delete", "3"])
        .assert()
        .success()
        .stdout(
            is_match(r"delete\s*\S\s*3\s*\S\s*1\b")
                .unwrap()
                .and(contains("Indexer ID")),
        );
    assert_eq!(sent(&memory), ["DELETE /api/v3/indexer/3"]);
}

#[test]
fn download_clients_delete_issues_delete_and_prints_receipt() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/{kind}/{id}", Canned::text(200, ""));

    sonarr()
        .against(&memory)
        .args(["download-clients", "delete", "3"])
        .assert()
        .success()
        .stdout(
            is_match(r"delete\s*\S\s*3\s*\S\s*1\b")
                .unwrap()
                .and(contains("Download Client ID")),
        );
    assert_eq!(sent(&memory), ["DELETE /api/v3/downloadclient/3"]);
}

#[test]
fn provider_help_lists_create_and_update() {
    for noun in [
        "indexers",
        "download-clients",
        "notifications",
        "import-lists",
    ] {
        sonarr()
            .args([noun, "--help"])
            .assert()
            .success()
            .stdout(is_match(r"(?m)^\s+create\b").unwrap())
            .stdout(is_match(r"(?m)^\s+update\b").unwrap());
    }
}

#[test]
fn provider_help_lists_bulk_edit_and_bulk_delete() {
    for noun in ["indexers", "download-clients", "import-lists"] {
        sonarr()
            .args([noun, "--help"])
            .assert()
            .success()
            .stdout(is_match(r"(?m)^\s+bulk-edit\b").unwrap())
            .stdout(is_match(r"(?m)^\s+bulk-delete\b").unwrap());
    }
}

#[test]
fn provider_create_and_update_help_state_the_flow_and_mask_rule() {
    for noun in [
        "indexers",
        "download-clients",
        "notifications",
        "import-lists",
    ] {
        sonarr()
            .args([noun, "create", "--help"])
            .assert()
            .success()
            .stdout(
                contains("schema --implementation")
                    .and(contains("********"))
                    .and(contains("--force-save")),
            );
        sonarr()
            .args([noun, "update", "--help"])
            .assert()
            .success()
            .stdout(
                contains(" get ")
                    .and(contains("********"))
                    .and(contains("--force-save")),
            );
    }
}

#[test]
fn provider_bulk_edit_tag_flags_require_each_other_before_configuration_access() {
    assert_usage_error_before_configuration_access(
        &["indexers", "bulk-edit", "--ids", "1", "--tag", "2"],
        "--apply-tags",
    );
    assert_usage_error_before_configuration_access(
        &["indexers", "bulk-edit", "--ids", "1", "--apply-tags", "add"],
        "--tag",
    );
}

#[test]
fn provider_bulk_edit_without_an_edit_flag_is_rejected_before_configuration_access() {
    for noun in ["indexers", "download-clients", "import-lists"] {
        assert_usage_error_before_configuration_access(
            &[noun, "bulk-edit", "--ids", "1"],
            "required arguments were not provided",
        );
    }
}

#[test]
fn provider_bulk_zero_ids_are_rejected_before_configuration_access() {
    assert_usage_error_before_configuration_access(
        &["indexers", "bulk-edit", "--ids", "3,0", "--priority", "10"],
        "--ids",
    );
    assert_usage_error_before_configuration_access(
        &[
            "indexers",
            "bulk-edit",
            "--ids",
            "3",
            "--tag",
            "0",
            "--apply-tags",
            "add",
        ],
        "--tag",
    );
    assert_usage_error_before_configuration_access(
        &[
            "import-lists",
            "bulk-edit",
            "--ids",
            "3",
            "--quality-profile-id",
            "0",
        ],
        "--quality-profile-id",
    );
    for noun in ["indexers", "download-clients", "import-lists"] {
        assert_usage_error_before_configuration_access(
            &[noun, "bulk-delete", "--ids", "0"],
            "--ids",
        );
    }
}

#[test]
fn provider_create_and_update_malformed_stdin_fail_before_any_request() {
    let cases = [
        ("indexers", "invalid indexer JSON"),
        ("download-clients", "invalid download client JSON"),
        ("notifications", "invalid notification JSON"),
        ("import-lists", "invalid import list JSON"),
    ];
    for (noun, context) in cases {
        for verb in ["create", "update"] {
            let memory = memory();

            sonarr()
                .against(&memory)
                .args([noun, verb, "-"])
                .write_stdin(r#"{"name": "Broken", "fields": ["#)
                .assert()
                .failure()
                .stderr(contains(context));
            assert!(memory.requests().is_empty(), "{noun} {verb}");
        }
    }
}

/// Every subcommand that reads a JSON `SOURCE`, with `-` for stdin and any
/// other required arguments.
const JSON_SOURCE_COMMANDS: &[&[&str]] = &[
    &["series", "season-pass", "-"],
    &["episode-files", "update", "-"],
    &["episode-files", "bulk-edit", "-"],
    &["quality-profiles", "create", "-"],
    &["quality-profiles", "update", "-"],
    &["manual-import", "reprocess", "-"],
    &[
        "manual-import",
        "commit",
        "--file",
        "-",
        "--import-mode",
        "move",
    ],
    &["indexers", "create", "-"],
    &["indexers", "update", "-"],
    &["download-clients", "create", "-"],
    &["download-clients", "update", "-"],
    &["notifications", "create", "-"],
    &["notifications", "update", "-"],
    &["import-lists", "create", "-"],
    &["import-lists", "update", "-"],
    &["exclusions", "create", "-"],
    &["exclusions", "update", "-"],
    &["custom-formats", "create", "-"],
    &["custom-formats", "update", "-"],
    &["auto-tagging", "create", "-"],
    &["auto-tagging", "update", "-"],
    &["settings", "update", "naming", "-"],
    &["settings", "update", "media-management", "-"],
    &["settings", "update", "indexer", "-"],
    &["settings", "update", "download-client", "-"],
    &["settings", "update", "import-list", "-"],
    &["delay-profiles", "create", "-"],
    &["delay-profiles", "update", "-"],
    &["release-profiles", "create", "-"],
    &["release-profiles", "update", "-"],
    &["quality-definitions", "update", "-"],
    &["quality-definitions", "bulk-edit", "-"],
];

#[test]
fn json_source_malformed_stdin_fails_before_configuration_access() {
    for args in JSON_SOURCE_COMMANDS {
        sonarr()
            .args(*args)
            .write_stdin(r#"{"name":"#)
            .assert()
            .failure()
            .stderr(contains("stdin: invalid ").and(contains("no API key configured").not()));
    }
}

#[test]
fn quality_definitions_update_renders_the_put_reply_without_a_refetch() {
    let memory = memory();
    let definitions = json!([
        {"id": 1, "quality": {"id": 1, "name": "SDTV", "source": "television", "resolution": 480},
         "title": "SDTV", "weight": 2, "minSize": 2.0, "maxSize": 100.0, "preferredSize": 95.0}
    ]);
    // Sonarr answers with every definition after the update, not only the ones sent.
    memory.respond(
        Method::PUT,
        "/api/v3/qualitydefinition/update",
        202,
        json!([
            {"id": 1, "quality": {"id": 1, "name": "SDTV", "source": "television", "resolution": 480},
             "title": "SDTV", "weight": 2, "minSize": 2.0, "maxSize": 100.0, "preferredSize": 95.0},
            {"id": 2, "quality": {"id": 4, "name": "HDTV-720p", "source": "television", "resolution": 720},
             "title": "HDTV-720p", "weight": 6, "minSize": 3.0, "maxSize": 125.0, "preferredSize": 120.0}
        ]),
    );

    sonarr()
        .against(&memory)
        .args(["--output", "csv", "quality-definitions", "bulk-edit", "-"])
        .write_stdin(definitions.to_string())
        .assert()
        .success()
        .stdout(diff(
            "ID,Title,Weight,MinSize,MaxSize,PreferredSize\n\
             1,SDTV,2,2,100,95\n\
             2,HDTV-720p,6,3,125,120\n",
        ));
    let request = only_request(&memory);
    assert_eq!(
        (request.method.clone(), request.path.as_str()),
        (Method::PUT, "/api/v3/qualitydefinition/update")
    );
    assert_eq!(json_body(&request), &definitions);
}

#[test]
fn json_source_wrongly_typed_stdin_fails_before_configuration_access() {
    sonarr()
        .args(["indexers", "create", "-"])
        .write_stdin("[]")
        .assert()
        .failure()
        .stderr(
            contains("stdin: invalid indexer JSON").and(contains("no API key configured").not()),
        );
}

#[test]
fn indexers_create_force_save_redacts_the_returned_indexer() {
    let memory = memory();
    memory.respond(Method::POST, "/api/v3/{kind}", 201, indexer_with_secret());

    let mut template = indexer_with_secret();
    template.as_object_mut().unwrap().remove("id");
    let stdout = sonarr()
        .against(&memory)
        .args([
            "--output",
            "json",
            "indexers",
            "create",
            "-",
            "--force-save",
        ])
        .write_stdin(template.to_string())
        .assert()
        .success()
        .get_output()
        .out
        .clone();
    assert!(!stdout.contains(INDEXER_SECRET), "leaked: {stdout}");
    assert!(stdout.contains("********"), "not masked: {stdout}");
    assert!(
        stdout.contains("https://api.nzbgeek.example"),
        "visible field missing: {stdout}"
    );
    let request = only_request(&memory);
    assert_eq!(
        (request.method.clone(), request.path.as_str()),
        (Method::POST, "/api/v3/indexer")
    );
    assert!(
        request
            .query
            .contains(&("forceSave".to_owned(), "true".to_owned())),
        "{:?}",
        request.query
    );
    let body = json_body(&request);
    assert_eq!(body["name"], "Nzbgeek");
    assert_eq!(body["fields"][0]["name"], "baseUrl");
    assert_eq!(body["fields"][1]["name"], "apiKey");
    assert_eq!(body["fields"][1]["value"], INDEXER_SECRET);
}

#[test]
fn notifications_update_sends_the_mask_and_redacts_the_returned_notification() {
    let memory = memory();
    // A masked update first fetches the stored notification, to check that the
    // kept secret's other settings are unchanged.
    memory.respond(
        Method::GET,
        "/api/v3/{kind}/{id}",
        200,
        notification_with_secret(),
    );
    memory.respond(
        Method::PUT,
        "/api/v3/{kind}/{id}",
        202,
        notification_with_secret(),
    );

    // Edited `get -o json` output: the secret is still the mask.
    let mut edited = notification_with_secret();
    edited["fields"][0]["value"] = "********".into();
    let stdout = sonarr()
        .against(&memory)
        .args(["--output", "json", "notifications", "update", "-"])
        .write_stdin(edited.to_string())
        .assert()
        .success()
        .get_output()
        .out
        .clone();
    assert!(!stdout.contains(NOTIFICATION_SECRET), "leaked: {stdout}");
    assert!(stdout.contains("********"), "not masked: {stdout}");
    assert!(
        stdout.contains("visible-user-key"),
        "visible field missing: {stdout}"
    );
    assert_eq!(
        sent(&memory),
        ["GET /api/v3/notification/4", "PUT /api/v3/notification/4"]
    );
    let requests = memory.requests();
    let put = &requests[1];
    assert!(
        !put.query.iter().any(|(name, _)| name == "forceSave"),
        "{:?}",
        put.query
    );
    let body = json_body(put);
    assert_eq!(body["id"], 4);
    assert_eq!(body["fields"][0]["name"], "apiKey");
    assert_eq!(body["fields"][0]["value"], "********");
}

#[test]
fn import_lists_bulk_edit_sends_only_set_fields_and_redacts_the_result() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/{kind}/bulk",
        202,
        json!([import_list_with_secret()]),
    );

    let stdout = run_against(
        &memory,
        &[
            "--output",
            "json",
            "import-lists",
            "bulk-edit",
            "--ids",
            "3,5",
            "--enable-automatic-add",
            "false",
            "--quality-profile-id",
            "4",
            "--tag",
            "2",
            "--tag",
            "7",
            "--apply-tags",
            "add",
        ],
    );
    assert!(!stdout.contains(IMPORT_LIST_SECRET), "leaked: {stdout}");
    assert!(stdout.contains("********"), "not masked: {stdout}");
    assert!(!stdout.contains("masked-auth-user"), "leaked: {stdout}");
    assert!(
        stdout.contains("visible-list-name"),
        "visible field missing: {stdout}"
    );
    let request = only_request(&memory);
    assert_eq!(
        (request.method.clone(), request.path.as_str()),
        (Method::PUT, "/api/v3/importlist/bulk")
    );
    assert_eq!(
        json_body(&request),
        &json!({
            "ids": [3, 5],
            "tags": [2, 7],
            "applyTags": "add",
            "enableAutomaticAdd": false,
            "qualityProfileId": 4
        })
    );
}

#[test]
fn indexers_bulk_edit_maps_every_flag_to_its_body_field() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/{kind}/bulk",
        202,
        json!([indexer_with_secret()]),
    );

    let stdout = run_against(
        &memory,
        &[
            "--output",
            "json",
            "indexers",
            "bulk-edit",
            "--ids",
            "1,2",
            "--enable-rss",
            "true",
            "--enable-automatic-search",
            "false",
            "--enable-interactive-search",
            "true",
            "--priority",
            "7",
            "--tag",
            "3",
            "--apply-tags",
            "add",
        ],
    );
    assert!(!stdout.contains(INDEXER_SECRET), "leaked: {stdout}");
    assert!(stdout.contains("Nzbgeek"), "{stdout}");
    let request = only_request(&memory);
    assert_eq!(
        (request.method.clone(), request.path.as_str()),
        (Method::PUT, "/api/v3/indexer/bulk")
    );
    assert_eq!(
        json_body(&request),
        &json!({
            "ids": [1, 2],
            "tags": [3],
            "applyTags": "add",
            "enableRss": true,
            "enableAutomaticSearch": false,
            "enableInteractiveSearch": true,
            "priority": 7
        })
    );
}

#[test]
fn download_clients_bulk_edit_maps_every_flag_to_its_body_field() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/{kind}/bulk",
        202,
        json!([
            {"id": 4, "name": "SABnzbd", "implementation": "Sabnzbd", "priority": 9, "enable": false}
        ]),
    );

    let stdout = run_against(
        &memory,
        &[
            "--output",
            "json",
            "download-clients",
            "bulk-edit",
            "--ids",
            "4,6",
            "--enable",
            "false",
            "--priority",
            "9",
            "--remove-completed-downloads",
            "true",
            "--remove-failed-downloads",
            "false",
        ],
    );
    assert!(stdout.contains("SABnzbd"), "{stdout}");
    let request = only_request(&memory);
    assert_eq!(
        (request.method.clone(), request.path.as_str()),
        (Method::PUT, "/api/v3/downloadclient/bulk")
    );
    assert_eq!(
        json_body(&request),
        &json!({
            "ids": [4, 6],
            "enable": false,
            "priority": 9,
            "removeCompletedDownloads": true,
            "removeFailedDownloads": false
        })
    );
}

#[test]
fn indexers_bulk_delete_sends_ids_and_prints_receipt() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/{kind}/bulk", Canned::text(200, ""));

    let stdout = run_against(
        &memory,
        &[
            "--output",
            "json",
            "indexers",
            "bulk-delete",
            "--ids",
            "3,4",
        ],
    );
    let receipt: serde_json::Value = serde_json::from_str(&stdout).expect("receipt is JSON");
    assert_eq!(receipt["operation"], "bulk-delete");
    assert_eq!(receipt["count"], 2);
    let request = only_request(&memory);
    assert_eq!(
        (request.method.clone(), request.path.as_str()),
        (Method::DELETE, "/api/v3/indexer/bulk")
    );
    assert_eq!(json_body(&request), &json!({"ids": [3, 4]}));
}

#[test]
fn custom_formats_bulk_delete_sends_ids_and_prints_receipt() {
    let memory = memory();
    memory.respond_with(
        Method::DELETE,
        "/api/v3/customformat/bulk",
        Canned::text(200, ""),
    );

    let args = ["custom-formats", "bulk-delete", "--ids", "3,4"];
    let table = run_against(&memory, &args);
    assert!(table.contains("Custom Format ID"), "{table}");
    assert!(table.contains("bulk-delete"), "{table}");

    let json = run_against(&memory, &[&["--output", "json"][..], &args].concat());
    let receipt: serde_json::Value = serde_json::from_str(&json).expect("receipt is JSON");
    assert_eq!(
        receipt,
        json!({"operation": "bulk-delete", "customFormatIds": [3, 4], "count": 2, "queued": false})
    );

    let csv = run_against(&memory, &[&["--output", "csv"][..], &args].concat());
    assert_eq!(
        csv,
        "Operation,Custom Format ID,Count,Queued\nbulk-delete,3,2,false\nbulk-delete,4,2,false\n"
    );
    assert_eq!(sent(&memory), ["DELETE /api/v3/customformat/bulk"; 3],);
    for request in memory.requests() {
        assert_eq!(json_body(&request), &json!({"ids": [3, 4]}));
    }
}

#[test]
fn custom_formats_bulk_edit_sends_ids_and_flag_and_prints_the_formats() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/customformat/bulk",
        202,
        json!([
            {"id": 3, "name": "x265", "includeCustomFormatWhenRenaming": false, "specifications": []},
            {"id": 4, "name": "HDR", "includeCustomFormatWhenRenaming": false, "specifications": []}
        ]),
    );

    let stdout = run_against(
        &memory,
        &[
            "--output",
            "json",
            "custom-formats",
            "bulk-edit",
            "--ids",
            "3,4",
            "--include-custom-format-when-renaming",
            "false",
        ],
    );
    let formats: serde_json::Value = serde_json::from_str(&stdout).expect("formats are JSON");
    let formats = formats.as_array().expect("formats are an array");
    let ids: Vec<_> = formats.iter().map(|cf| cf["id"].clone()).collect();
    assert_eq!(ids, [json!(3), json!(4)]);
    assert_eq!(formats[1]["name"], "HDR");
    assert_eq!(formats[0]["includeCustomFormatWhenRenaming"], false);
    let request = only_request(&memory);
    assert_eq!(
        (request.method.clone(), request.path.as_str()),
        (Method::PUT, "/api/v3/customformat/bulk")
    );
    assert_eq!(
        json_body(&request),
        &json!({"ids": [3, 4], "includeCustomFormatWhenRenaming": false})
    );
}

#[test]
fn custom_formats_bulk_usage_errors_are_rejected_before_configuration_access() {
    for verb in ["bulk-edit", "bulk-delete"] {
        assert_usage_error_before_configuration_access(&["custom-formats", verb], "--ids");
    }
    assert_usage_error_before_configuration_access(
        &[
            "custom-formats",
            "bulk-edit",
            "--ids",
            "0",
            "--include-custom-format-when-renaming",
            "true",
        ],
        "--ids",
    );
    assert_usage_error_before_configuration_access(
        &["custom-formats", "bulk-delete", "--ids", "3,0"],
        "--ids",
    );
    assert_usage_error_before_configuration_access(
        &["custom-formats", "bulk-edit", "--ids", "3"],
        "--include-custom-format-when-renaming",
    );
}

/// An `InMemory` Sonarr accepting `PUT /api/v3/series/editor`, for the
/// bulk-edit receipt tests.
fn series_editor() -> InMemory {
    let memory = memory();
    memory.respond_with(Method::PUT, "/api/v3/series/editor", Canned::text(202, ""));
    memory
}

/// Asserts `memory` received one request unmonitoring series 4 and 9.
fn assert_series_bulk_edit_sent(memory: &InMemory) {
    let request = only_request(memory);
    assert_eq!(
        (request.method.clone(), request.path.as_str()),
        (Method::PUT, "/api/v3/series/editor")
    );
    assert_eq!(
        json_body(&request),
        &json!({"seriesIds": [4, 9], "monitored": false})
    );
}

#[test]
fn series_bulk_edit_json_receipt_is_byte_for_byte_stable() {
    let memory = series_editor();

    sonarr()
        .against(&memory)
        .args([
            "--output",
            "json",
            "series",
            "bulk-edit",
            "--ids",
            "4,9",
            "--monitored",
            "false",
        ])
        .assert()
        .success()
        .stdout(diff(
            "{\n  \"operation\": \"bulk-edit\",\n  \"seriesIds\": [\n    4,\n    9\n  ],\n  \"count\": 2,\n  \"queued\": false\n}\n",
        ));
    assert_series_bulk_edit_sent(&memory);
}

#[test]
fn series_bulk_edit_csv_receipt_is_byte_for_byte_stable() {
    let memory = series_editor();

    sonarr()
        .against(&memory)
        .args([
            "--output",
            "csv",
            "series",
            "bulk-edit",
            "--ids",
            "4,9",
            "--monitored",
            "false",
        ])
        .assert()
        .success()
        .stdout(diff(
            "Operation,Series ID,Count,Queued\nbulk-edit,4,2,false\nbulk-edit,9,2,false\n",
        ));
    assert_series_bulk_edit_sent(&memory);
}

/// Checks the paged JSON command boundary, including fields unknown to the models.
fn assert_paged_json(endpoint: &str, command: &[&str]) {
    let populated = json!({
        "page": 3, "pageSize": 2, "totalRecords": 26,
        "sortKey": "id", "sortDirection": "descending",
        "futurePagingField": {"cursor": "next-page"},
        "records": [{"id": 7, "futureRecordField": "kept"}, {"id": 4}]
    });
    let expected = r#"{
  "items": [
    {
      "id": 7,
      "futureRecordField": "kept"
    },
    {
      "id": 4
    }
  ],
  "count": 2,
  "page": 3,
  "page_size": 2,
  "total_records": 26
}
"#;
    for (response, printed) in [
        (populated, expected),
        (
            json!({"records": null, "page": -1, "totalRecords": 0}),
            "{\n  \"items\": [],\n  \"count\": 0,\n  \"total_records\": 0\n}\n",
        ),
        (json!({}), "{\n  \"items\": [],\n  \"count\": 0\n}\n"),
    ] {
        let memory = memory();
        memory.respond(Method::GET, endpoint, 200, response);
        let mut args = vec!["--output", "json"];
        args.extend_from_slice(command);
        assert_eq!(run_against(&memory, &args), printed);
        assert_eq!(sent(&memory), [format!("GET {endpoint}")]);
    }
}

#[test]
fn blocklist_list_json_prints_items_page() {
    assert_paged_json("/api/v3/blocklist", &["blocklist", "list"]);
}

#[test]
fn history_list_json_prints_items_page() {
    assert_paged_json("/api/v3/history", &["history", "list"]);
}

#[test]
fn queue_list_json_prints_items_page() {
    assert_paged_json("/api/v3/queue", &["queue", "list"]);
}

#[test]
fn logs_list_json_prints_items_page() {
    assert_paged_json("/api/v3/log", &["logs", "list"]);
}

#[test]
fn exclusions_list_json_prints_items_page() {
    assert_paged_json("/api/v3/importlistexclusion/paged", &["exclusions", "list"]);
}

#[test]
fn wanted_missing_json_prints_items_page() {
    assert_paged_json("/api/v3/wanted/missing", &["wanted", "missing"]);
}

#[test]
fn wanted_cutoff_json_prints_items_page() {
    assert_paged_json("/api/v3/wanted/cutoff", &["wanted", "cutoff"]);
}

#[test]
fn logs_files_json_remains_an_unpaged_array() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/log/file",
        200,
        json!([{"id": 7, "filename": "sonarr.txt"}]),
    );
    assert_eq!(
        run_against(&memory, &["--output", "json", "logs", "files"]),
        "[\n  {\n    \"id\": 7,\n    \"filename\": \"sonarr.txt\"\n  }\n]\n"
    );
    assert_eq!(sent(&memory), ["GET /api/v3/log/file"]);
}
