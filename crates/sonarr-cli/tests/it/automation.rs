//! Notifications, import lists, exclusions, custom formats, auto tagging,
//! remote path mappings, completions and man pages, verbosity, profile
//! commands, and episode monitoring and season-pass commands.

use predicates::prelude::PredicateBooleanExt;
use predicates::str::{contains, diff, is_match};
use serde_json::json;
use sonarr_core::Method;
use sonarr_core::testing::{Canned, InMemory};

use crate::common::memory;
use crate::common::{
    IMPORT_LIST_SECRET, NOTIFICATION_SECRET, import_list_with_secret, json_body,
    notification_with_secret, only_request, run_against, sent, sonarr,
};

#[test]
fn help_lists_automation_subcommands() {
    sonarr()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("commands").and(contains("releases")));
}

#[test]
fn notifications_help_lists_operations() {
    sonarr()
        .args(["notifications", "--help"])
        .assert()
        .success()
        .stdout(
            contains("list")
                .and(contains("get"))
                .and(contains("schema"))
                .and(is_match(r"(?m)^\s+test-all\b").unwrap())
                .and(is_match(r"(?m)^\s+test\b").unwrap())
                .and(contains("delete")),
        );
}

#[test]
fn notifications_test_all_reports_results_when_sonarr_answers_400() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/{kind}/testall",
        400,
        json!([
            {"id": 1, "isValid": true, "validationFailures": []},
            {"id": 2, "isValid": false, "validationFailures": [
                {"propertyName": "webHookUrl", "errorMessage": "Unable to post to webhook", "severity": "error"}
            ]}
        ]),
    );
    memory.respond(
        Method::GET,
        "/api/v3/{kind}",
        200,
        json!([
            {"id": 1, "name": "Discord"},
            {"id": 2, "name": "Webhook"}
        ]),
    );

    sonarr()
        .against(&memory)
        .args(["notifications", "test-all"])
        .assert()
        .code(3)
        .stdout(contains("Discord").and(contains("Webhook")))
        .stderr(diff("sonarr: 1 of 2 notification tests failed\n"));
    assert_eq!(
        sent(&memory),
        [
            "POST /api/v3/notification/testall",
            "GET /api/v3/notification"
        ]
    );
}

#[test]
fn notifications_get_maps_404_to_not_found() {
    let memory = memory();
    memory.respond_with(Method::GET, "/api/v3/{kind}/{id}", Canned::text(404, ""));

    sonarr()
        .against(&memory)
        .args(["notifications", "get", "99"])
        .assert()
        .failure()
        .stderr(contains("Notification 99 not found."));
    assert_eq!(sent(&memory), ["GET /api/v3/notification/99"]);
}

/// An `InMemory` that answers `GET` requests to `route` with `body`.
fn serving(route: &str, body: serde_json::Value) -> InMemory {
    let memory = memory();
    memory.respond(Method::GET, route, 200, body);
    memory
}

#[test]
fn notifications_list_redacts_secrets() {
    let memory = serving("/api/v3/{kind}", json!([notification_with_secret()]));

    sonarr()
        .against(&memory)
        .args(["--output", "json", "notifications", "list"])
        .assert()
        .success()
        .stdout(
            contains(NOTIFICATION_SECRET)
                .not()
                .and(contains("********"))
                .and(contains("visible-user-key")),
        );
    assert_eq!(sent(&memory), ["GET /api/v3/notification"]);
}

#[test]
fn notifications_get_redacts_secrets() {
    let memory = serving("/api/v3/{kind}/{id}", notification_with_secret());

    sonarr()
        .against(&memory)
        .args(["--output", "json", "notifications", "get", "4"])
        .assert()
        .success()
        .stdout(
            contains(NOTIFICATION_SECRET)
                .not()
                .and(contains("********"))
                .and(contains("visible-user-key")),
        );
    assert_eq!(sent(&memory), ["GET /api/v3/notification/4"]);
}

#[test]
fn notifications_schema_redacts_secrets() {
    let memory = serving("/api/v3/{kind}/schema", json!([notification_with_secret()]));

    sonarr()
        .against(&memory)
        .args(["--output", "json", "notifications", "schema"])
        .assert()
        .success()
        .stdout(
            contains(NOTIFICATION_SECRET)
                .not()
                .and(contains("********"))
                .and(contains("visible-user-key")),
        );
    assert_eq!(sent(&memory), ["GET /api/v3/notification/schema"]);
}

#[test]
fn notifications_schema_implementation_redacts_secrets() {
    let memory = serving("/api/v3/{kind}/schema", json!([notification_with_secret()]));

    sonarr()
        .against(&memory)
        .args([
            "--output",
            "json",
            "notifications",
            "schema",
            "--implementation",
            "pushover",
        ])
        .assert()
        .success()
        .stdout(
            contains(NOTIFICATION_SECRET)
                .not()
                .and(contains("********"))
                .and(contains("visible-user-key")),
        );
    assert_eq!(sent(&memory), ["GET /api/v3/notification/schema"]);
}

#[test]
fn import_lists_help_lists_operations() {
    sonarr()
        .args(["import-lists", "--help"])
        .assert()
        .success()
        .stdout(
            is_match(r"(?m)^\s+list\b")
                .unwrap()
                .and(is_match(r"(?m)^\s+get\b").unwrap())
                .and(is_match(r"(?m)^\s+schema\b").unwrap())
                .and(is_match(r"(?m)^\s+test\b").unwrap())
                .and(is_match(r"(?m)^\s+test-all\b").unwrap())
                .and(is_match(r"(?m)^\s+delete\b").unwrap())
                .and(contains(
                    "List configured import lists (secret fields redacted)",
                )),
        );
}

#[test]
fn exclusions_help_lists_operations_without_bulk_add() {
    sonarr()
        .args(["exclusions", "--help"])
        .assert()
        .success()
        .stdout(
            is_match(r"(?m)^\s+list\b")
                .unwrap()
                .and(is_match(r"(?m)^\s+get\b").unwrap())
                .and(is_match(r"(?m)^\s+create\b").unwrap())
                .and(is_match(r"(?m)^\s+update\b").unwrap())
                .and(is_match(r"(?m)^\s+delete\b").unwrap())
                .and(is_match(r"(?m)^\s+bulk-delete\b").unwrap())
                .and(contains("bulk-add").not()),
        );
}

#[test]
fn exclusions_list_help_lists_paging_flags() {
    sonarr()
        .args(["exclusions", "list", "--help"])
        .assert()
        .success()
        .stdout(
            contains("--page ")
                .and(contains("--page-size"))
                .and(contains("--sort-key"))
                .and(contains("--sort-direction")),
        );
}

#[test]
fn import_lists_get_zero_id_is_rejected_before_configuration_access() {
    sonarr()
        .args(["import-lists", "get", "0"])
        .assert()
        .code(2)
        .stderr(
            contains("invalid value '0' for '<ID>'").and(contains("no API key configured").not()),
        );
}

#[test]
fn exclusions_bulk_delete_rejects_positional_ids() {
    sonarr()
        .args(["exclusions", "bulk-delete", "3", "4"])
        .assert()
        .code(2)
        .stderr(contains("unexpected argument '3'"));
}

#[test]
fn exclusions_bulk_delete_zero_id_is_rejected_before_configuration_access() {
    sonarr()
        .args(["exclusions", "bulk-delete", "--ids", "11,0"])
        .assert()
        .code(2)
        .stderr(
            contains("invalid value '0' for '--ids <IDS>'")
                .and(contains("no API key configured").not()),
        );
}

#[test]
fn import_lists_list_get_and_schema_redact_secrets() {
    let cases: [(&str, &str, serde_json::Value, &[&str]); 4] = [
        (
            "/api/v3/{kind}",
            "/api/v3/importlist",
            json!([import_list_with_secret()]),
            &["import-lists", "list"],
        ),
        (
            "/api/v3/{kind}/{id}",
            "/api/v3/importlist/3",
            import_list_with_secret(),
            &["import-lists", "get", "3"],
        ),
        (
            "/api/v3/{kind}/schema",
            "/api/v3/importlist/schema",
            json!([import_list_with_secret()]),
            &["import-lists", "schema"],
        ),
        (
            "/api/v3/{kind}/schema",
            "/api/v3/importlist/schema",
            json!([import_list_with_secret()]),
            &[
                "import-lists",
                "schema",
                "--implementation",
                "traktuserimport",
            ],
        ),
    ];
    for (route, api_path, body, args) in cases {
        let memory = serving(route, body);
        let mut full = vec!["--output", "json"];
        full.extend_from_slice(args);
        let stdout = run_against(&memory, &full);
        assert!(
            !stdout.contains(IMPORT_LIST_SECRET),
            "{args:?} leaked: {stdout}"
        );
        assert!(stdout.contains("********"), "{args:?} not masked: {stdout}");
        assert!(
            !stdout.contains("masked-auth-user"),
            "{args:?} leaked: {stdout}"
        );
        assert!(stdout.contains("visible-list-name"), "{args:?}: {stdout}");
        assert_eq!(sent(&memory), [format!("GET {api_path}")], "{args:?}");
    }
}

#[test]
fn import_lists_test_all_reports_results_when_sonarr_answers_400() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/{kind}/testall",
        400,
        json!([
            {"id": 3, "isValid": true, "validationFailures": []},
            {"id": 4, "isValid": false, "validationFailures": [
                {"propertyName": "accessToken", "errorMessage": "Unauthorized", "severity": "error"}
            ]}
        ]),
    );
    memory.respond(
        Method::GET,
        "/api/v3/{kind}",
        200,
        json!([
            {"id": 3, "name": "Trakt Watchlist"},
            {"id": 4, "name": "Plex Watchlist"}
        ]),
    );

    let assert = sonarr()
        .against(&memory)
        .args(["import-lists", "test-all"])
        .assert()
        .code(3);
    let run = assert.get_output();
    assert_eq!(run.err, "sonarr: 1 of 2 import list tests failed\n");
    assert!(run.out.contains("Trakt Watchlist"), "{}", run.out);
    assert!(run.out.contains("Plex Watchlist"), "{}", run.out);
    assert_eq!(
        sent(&memory),
        ["POST /api/v3/importlist/testall", "GET /api/v3/importlist"]
    );
}

#[test]
fn import_lists_delete_issues_delete_and_prints_receipt() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/{kind}/{id}", Canned::text(200, ""));

    let stdout = run_against(
        &memory,
        &["--output", "json", "import-lists", "delete", "3"],
    );
    let receipt: serde_json::Value = serde_json::from_str(&stdout).expect("receipt is JSON");
    assert_eq!(receipt["operation"], "delete");
    assert_eq!(receipt["count"], 1);
    assert_eq!(sent(&memory), ["DELETE /api/v3/importlist/3"]);
}

#[test]
fn exclusions_create_malformed_stdin_fails_before_any_request() {
    let memory = memory();
    memory.respond(Method::POST, "/api/v3/importlistexclusion", 201, json!({}));

    sonarr()
        .against(&memory)
        .args(["exclusions", "create", "-"])
        .write_stdin(r#"{"tvdbId": 81189, "title": "#)
        .assert()
        .failure()
        .stderr(contains("invalid exclusion JSON"));
    assert!(sent(&memory).is_empty(), "{:?}", sent(&memory));
}

#[test]
fn exclusions_create_posts_document_and_prints_created_exclusion() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/importlistexclusion",
        201,
        json!({"id": 13, "tvdbId": 81189, "title": "Breaking Bad"}),
    );

    sonarr()
        .against(&memory)
        .args(["--output", "csv", "exclusions", "create", "-"])
        .write_stdin(r#"{"tvdbId": 81189, "title": "Breaking Bad"}"#)
        .assert()
        .success()
        .stdout(diff("ID,TVDB ID,Title\n13,81189,Breaking Bad\n"));
    let request = only_request(&memory);
    assert_eq!(
        format!("{} {}", request.method, request.path),
        "POST /api/v3/importlistexclusion"
    );
    assert_eq!(
        json_body(&request),
        &json!({"tvdbId": 81189, "title": "Breaking Bad"})
    );
}

#[test]
fn exclusions_list_sends_paging_and_prints_records() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/importlistexclusion/paged",
        200,
        json!({
            "page": 2,
            "pageSize": 500,
            "totalRecords": 501,
            "records": [{"id": 11, "tvdbId": 81189, "title": "Breaking Bad"}]
        }),
    );

    let stdout = run_against(
        &memory,
        &[
            "--output",
            "csv",
            "exclusions",
            "list",
            "--page",
            "2",
            "--page-size",
            "500",
        ],
    );
    assert_eq!(stdout, "ID,TVDB ID,Title\n11,81189,Breaking Bad\n");
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/importlistexclusion/paged");
    for pair in [("page", "2"), ("pageSize", "500")] {
        assert!(
            request
                .query
                .iter()
                .any(|(key, value)| (key.as_str(), value.as_str()) == pair),
            "{pair:?} missing from {:?}",
            request.query
        );
    }
}

#[test]
fn exclusions_bulk_delete_sends_ids_and_prints_receipt() {
    let memory = memory();
    memory.respond_with(
        Method::DELETE,
        "/api/v3/importlistexclusion/bulk",
        Canned::text(200, ""),
    );

    let stdout = run_against(
        &memory,
        &[
            "--output",
            "json",
            "exclusions",
            "bulk-delete",
            "--ids",
            "3,4",
        ],
    );
    let receipt: serde_json::Value = serde_json::from_str(&stdout).expect("receipt is JSON");
    assert_eq!(receipt["operation"], "bulk-delete");
    assert_eq!(receipt["count"], 2);
    let request = only_request(&memory);
    assert_eq!(request.method, Method::DELETE);
    assert_eq!(request.path, "/api/v3/importlistexclusion/bulk");
    assert_eq!(json_body(&request), &json!({"ids": [3, 4]}));
}

#[test]
fn custom_formats_help_lists_operations() {
    sonarr()
        .args(["custom-formats", "--help"])
        .assert()
        .success()
        .stdout(
            contains("list")
                .and(contains("get"))
                .and(contains("schema"))
                .and(contains("create"))
                .and(contains("update"))
                .and(contains("delete"))
                .and(contains("bulk-edit"))
                .and(contains("bulk-delete")),
        );
}

#[test]
fn auto_tagging_help_lists_operations() {
    sonarr()
        .args(["auto-tagging", "--help"])
        .assert()
        .success()
        .stdout(
            contains("list")
                .and(contains("get"))
                .and(contains("schema"))
                .and(contains("create"))
                .and(contains("update"))
                .and(contains("delete")),
        );
}

#[test]
fn auto_tagging_delete_zero_id_is_rejected_before_configuration_access() {
    sonarr()
        .args(["auto-tagging", "delete", "0"])
        .assert()
        .code(2)
        .stderr(
            contains("invalid value '0' for '<ID>'").and(contains("no API key configured").not()),
        );
}

#[test]
fn auto_tagging_list_empty_prints_no_rules_message() {
    let memory = serving("/api/v3/autotagging", json!([]));

    sonarr()
        .against(&memory)
        .args(["auto-tagging", "list"])
        .assert()
        .success()
        .stdout(contains("No auto-tagging rules."));
    assert_eq!(sent(&memory), ["GET /api/v3/autotagging"]);
}

#[test]
fn remote_path_mappings_help_lists_operations() {
    sonarr()
        .args(["remote-path-mappings", "--help"])
        .assert()
        .success()
        .stdout(
            contains("list")
                .and(contains("get"))
                .and(contains("create"))
                .and(contains("update"))
                .and(contains("delete")),
        );
}

#[test]
fn remote_path_mappings_update_missing_path_is_rejected_before_configuration_access() {
    sonarr()
        .args([
            "remote-path-mappings",
            "update",
            "1",
            "--host",
            "sabnzbd",
            "--remote-path",
            "/downloads/",
        ])
        .assert()
        .code(2)
        .stderr(
            contains("the following required arguments were not provided")
                .and(contains("--local-path <LOCAL_PATH>"))
                .and(contains("no API key configured").not()),
        );
}

#[test]
fn completions_generates_static_script() {
    sonarr()
        .args(["completions", "bash"])
        .assert()
        .success()
        .stdout(contains("sonarr"));
}

#[test]
fn completions_generates_nushell_script() {
    sonarr()
        .args(["completions", "nushell"])
        .assert()
        .success()
        .stdout(contains("export extern sonarr"));
}

#[test]
fn man_generates_pages() {
    let dir = tempfile::tempdir().unwrap();
    sonarr().arg("man").arg(dir.path()).assert().success();
    assert!(dir.path().join("sonarr.1").exists());
}

#[test]
fn help_lists_verbosity_flags() {
    sonarr()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("--verbose").and(contains("--quiet")));
}

// Completions return before any client is built, so `-v` is checked by
// the parser alone.
#[test]
fn verbosity_flag_parses() {
    sonarr()
        .args(["-v", "completions", "bash"])
        .assert()
        .success();
}

#[test]
fn help_lists_flat_profile_commands() {
    sonarr()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("quality-profiles").and(contains("language-profiles")));
}

#[test]
fn help_lists_reference_list_commands() {
    sonarr().arg("--help").assert().success().stdout(
        is_match(r"(?m)^\s+languages\b")
            .unwrap()
            .and(is_match(r"(?m)^\s+indexer-flags\b").unwrap()),
    );
}

#[test]
fn old_profile_command_is_rejected() {
    sonarr()
        .args(["profile", "quality", "list"])
        .assert()
        .code(2)
        .stderr(contains("unrecognized subcommand 'profile'"));
}

#[test]
fn series_help_lists_bulk_operations() {
    sonarr()
        .args(["series", "--help"])
        .assert()
        .success()
        .stdout(contains("bulk-edit").and(contains("bulk-delete")));
}

#[test]
fn episodes_help_lists_monitor() {
    sonarr()
        .args(["episodes", "--help"])
        .assert()
        .success()
        .stdout(is_match(r"(?m)^\s+monitor\b").unwrap());
}

#[test]
fn series_help_lists_season_pass() {
    sonarr()
        .args(["series", "--help"])
        .assert()
        .success()
        .stdout(is_match(r"(?m)^\s+season-pass\b").unwrap());
}

#[test]
fn episodes_monitor_zero_id_is_rejected_before_configuration_access() {
    sonarr()
        .args(["episodes", "monitor", "--episode-ids", "0", "true"])
        .assert()
        .code(2)
        .stderr(
            contains("invalid value '0' for '--episode-ids <EPISODE_IDS>'")
                .and(contains("no API key configured").not()),
        );
}

/// An unmonitored, fileless episode of series 12's first season.
fn unmonitored_episode(id: u32, number: u32, title: &str, air_date: &str) -> serde_json::Value {
    json!({
        "id": id,
        "seriesId": 12,
        "seasonNumber": 1,
        "episodeNumber": number,
        "title": title,
        "airDate": air_date,
        "hasFile": false,
        "monitored": false
    })
}

#[test]
fn episodes_monitor_puts_ids_and_prints_updated_episodes() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/episode/monitor",
        202,
        json!([
            unmonitored_episode(101, 1, "Pilot", "2019-01-07"),
            unmonitored_episode(102, 2, "The Second Case", "2019-01-14"),
        ]),
    );

    let stdout = run_against(
        &memory,
        &[
            "--output",
            "csv",
            "episodes",
            "monitor",
            "--episode-ids",
            "101,102",
            "false",
        ],
    );
    assert_eq!(
        stdout,
        "ID,Season,Episode,Title,Aired,HasFile,Monitored\n\
         101,1,1,Pilot,2019-01-07,false,false\n\
         102,1,2,The Second Case,2019-01-14,false,false\n"
    );
    let request = only_request(&memory);
    assert_eq!(
        format!("{} {}", request.method, request.path),
        "PUT /api/v3/episode/monitor"
    );
    assert_eq!(
        json_body(&request),
        &json!({"episodeIds": [101, 102], "monitored": false})
    );
}

#[test]
fn series_update_without_an_id_fails_before_any_request() {
    let memory = memory();
    sonarr()
        .against(&memory)
        .args(["series", "update", "-"])
        .write_stdin(r#"{"title": "Severance"}"#)
        .assert()
        .failure()
        .stderr(contains("series has no id; cannot target the update"));
    assert!(sent(&memory).is_empty(), "{:?}", sent(&memory));
}

#[test]
fn series_update_puts_the_series_to_its_id() {
    let memory = memory();
    let series = json!({"id": 12, "title": "Severance", "path": "/tv/Severance"});
    memory.respond(Method::PUT, "/api/v3/series/{id}", 202, series.clone());
    sonarr()
        .against(&memory)
        .args(["--output", "json", "series", "update", "-"])
        .write_stdin(series.to_string())
        .assert()
        .success();
    let request = only_request(&memory);
    assert_eq!(
        (
            format!("{} {}", request.method, request.path),
            request.query.clone()
        ),
        ("PUT /api/v3/series/12".to_owned(), Vec::new())
    );
    assert_eq!(json_body(&request), &series);
}

#[test]
fn series_season_pass_malformed_stdin_fails_before_any_request() {
    let memory = memory();
    memory.respond(Method::POST, "/api/v3/seasonpass", 202, json!({}));

    sonarr()
        .against(&memory)
        .args(["series", "season-pass", "-"])
        .write_stdin(r#"{"series": [{"id": 12, "seasons": ["#)
        .assert()
        .failure()
        .stderr(contains("invalid season pass JSON"));
    assert!(sent(&memory).is_empty(), "{:?}", sent(&memory));
}

/// Core season-pass rules run during preparation, before config or any request.
#[test]
fn series_season_pass_ignore_flags_require_monitor_before_config() {
    sonarr()
        .args(["series", "season-pass", "-"])
        .write_stdin(
            r#"{"series":[{"id":5}],"monitoringOptions":{"ignoreEpisodesWithFiles":false}}"#,
        )
        .assert()
        .failure()
        .stderr(
            contains(
                "invalid request: ignore_episodes_with_files and ignore_episodes_without_files require monitor",
            )
            .and(contains("no API key configured").not()),
        );
}

#[test]
fn series_season_pass_posts_document_and_prints_receipt() {
    let memory = memory();
    memory.respond(Method::POST, "/api/v3/seasonpass", 202, json!({}));

    let stdout = sonarr()
        .against(&memory)
        .args(["--output", "json", "series", "season-pass", "-"])
        .write_stdin(
            r#"{"series": [{"id": 12, "monitored": true, "seasons": [{"seasonNumber": 1, "monitored": false}, {"seasonNumber": 2, "monitored": true}]}]}"#,
        )
        .assert()
        .success()
        .get_output()
        .out
        .clone();
    let receipt: serde_json::Value = serde_json::from_str(&stdout).expect("receipt is JSON");
    assert_eq!(
        receipt,
        json!({"operation": "season-pass", "seriesIds": [12], "count": 1, "queued": false})
    );
    let request = only_request(&memory);
    assert_eq!(
        format!("{} {}", request.method, request.path),
        "POST /api/v3/seasonpass"
    );
    assert_eq!(
        json_body(&request),
        &json!({
            "series": [{
                "id": 12,
                "monitored": true,
                "seasons": [
                    {"seasonNumber": 1, "monitored": false},
                    {"seasonNumber": 2, "monitored": true}
                ]
            }]
        })
    );
}
