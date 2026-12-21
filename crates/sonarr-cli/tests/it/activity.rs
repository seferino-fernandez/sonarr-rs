//! API key resolution, history, queue, calendar, naming examples and episodes.

use predicates::prelude::PredicateBooleanExt;
use predicates::str::{contains, is_match};
use serde_json::json;
use sonarr_core::Method;
use sonarr_core::testing::{Canned, Recorded};
use wiremock::matchers::{method, path};
use wiremock::{Mock, ResponseTemplate};

use crate::common::{fixture, memory};
use crate::common::{json_body, mock_server, only_request, sent, sonarr};

/// An empty paging resource, as the paged activity endpoints return it.
fn empty_page() -> serde_json::Value {
    json!({"page": 1, "pageSize": 20, "totalRecords": 0, "records": []})
}

/// `pairs` as owned query pairs, for comparing with a recorded query.
fn query(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

/// The value of every `key` pair in `request`'s query, in the order sent.
fn values<'a>(request: &'a Recorded, key: &str) -> Vec<&'a str> {
    request
        .query
        .iter()
        .filter(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
        .collect()
}

#[test]
fn help_lists_activity_read_subcommands() {
    sonarr()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("calendar").and(contains("wanted")));
}

#[test]
fn missing_api_key_errors_clearly() {
    sonarr()
        .args(["status"])
        .assert()
        .failure()
        .stderr(contains("no API key configured"));
}

#[test]
fn api_key_flag_wins_without_reading_the_key_file_variable() {
    let (runtime, server) = mock_server();
    runtime.block_on(async {
        Mock::given(method("GET"))
            .and(path("/api/v3/system/status"))
            .and(wiremock::matchers::header("X-Api-Key", "test-key"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "appName": "Sonarr",
                "instanceName": "Sonarr",
                "version": "5.0.0.3001",
                "osName": "ubuntu",
                "runtimeVersion": "8.0.11"
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api"))
            .and(wiremock::matchers::header("X-Api-Key", "test-key"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("X-Application-Version", "5.0.0.3001")
                    .set_body_json(fixture("v3", "api_info_v3_current")),
            )
            .expect(1)
            .mount(&server)
            .await;
    });
    sonarr()
        .env(
            "SONARR_API_KEY_FILE",
            "/nonexistent/sonarr-cli-test-api-key",
        )
        .args([
            "--api-key",
            "test-key",
            "--base-url",
            &server.uri(),
            "status",
        ])
        .assert()
        .success();
    runtime.block_on(server.verify());
}

#[test]
fn blank_api_key_flag_errors_naming_the_flag() {
    sonarr()
        .env("SONARR_API_KEY", "from-env")
        .args(["--api-key", " ", "status"])
        .assert()
        .failure()
        .stderr(contains("--api-key is blank"));
}

#[test]
fn help_lists_activity_write_subcommands() {
    sonarr().arg("--help").assert().success().stdout(
        contains("queue")
            .and(contains("history"))
            .and(contains("blocklist")),
    );
}

#[test]
fn history_help_lists_series_subcommand() {
    sonarr()
        .args(["history", "--help"])
        .assert()
        .success()
        .stdout(contains("series").and(contains("Show full history for one series")));
}

#[test]
fn history_series_zero_id_is_rejected_before_configuration_access() {
    sonarr()
        .args(["history", "series", "0"])
        .assert()
        .code(2)
        .stderr(
            contains("invalid value '0' for '<SERIES_ID>'")
                .and(contains("no API key configured").not()),
        );
}

#[test]
fn queue_bulk_delete_rejects_positional_ids() {
    sonarr()
        .args(["queue", "bulk-delete", "3", "4"])
        .assert()
        .code(2)
        .stderr(contains("unexpected argument '3'"));
}

#[test]
fn queue_removal_flags_require_values() {
    for args in [
        &["queue", "delete", "5"][..],
        &["queue", "bulk-delete", "--ids", "3,4"],
    ] {
        for flag in ["--remove-from-client", "--change-category"] {
            sonarr()
                .args(args.iter().copied())
                .args([flag])
                .assert()
                .code(2)
                .stderr(contains("a value is required").and(contains(flag)));
        }
    }
}

#[test]
fn queue_help_lists_bulk_subcommands() {
    sonarr()
        .args(["queue", "--help"])
        .assert()
        .success()
        .stdout(contains("bulk-grab").and(contains("bulk-delete")));
}

#[test]
fn queue_grab_bulk_without_ids_is_rejected_before_configuration_access() {
    sonarr()
        .args(["queue", "bulk-grab"])
        .assert()
        .code(2)
        .stderr(
            contains("the following required arguments were not provided")
                .and(contains("<IDS>..."))
                .and(contains("no API key configured").not()),
        );
}

#[test]
fn queue_remove_bulk_omits_unset_options() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/queue/bulk", Canned::text(200, ""));

    sonarr()
        .against(&memory)
        .args(["queue", "bulk-delete", "--ids", "3,4"])
        .assert()
        .success()
        .stdout(
            is_match(r"bulk-delete\s*\S\s*3\s*\S\s*2\b")
                .unwrap()
                .and(contains("Queue Item ID")),
        );
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/queue/bulk");
    assert_eq!(
        request.query,
        query(&[("blocklist", "false"), ("skipRedownload", "false"),])
    );
    assert_eq!(json_body(&request), &json!({"ids": [3, 4]}));
}

#[test]
fn queue_remove_bulk_remove_from_client_false_opts_out() {
    for (remove, change) in [("false", "true"), ("true", "false")] {
        let memory = memory();
        memory.respond_with(Method::DELETE, "/api/v3/queue/bulk", Canned::text(200, ""));
        sonarr()
            .against(&memory)
            .args([
                "queue",
                "bulk-delete",
                "--ids",
                "7",
                "--remove-from-client",
                remove,
                "--change-category",
                change,
            ])
            .assert()
            .success()
            .stdout(is_match(r"bulk-delete\s*\S\s*7\s*\S\s*1\b").unwrap());
        let request = only_request(&memory);
        assert_eq!(request.path, "/api/v3/queue/bulk");
        assert_eq!(values(&request, "removeFromClient"), [remove]);
        assert_eq!(values(&request, "changeCategory"), [change]);
    }
}

#[test]
fn queue_and_history_list_help_show_include_defaults() {
    for command in ["queue", "history"] {
        sonarr()
            .args([command, "list", "--help"])
            .assert()
            .success()
            .stdout(
                is_match(r"--include-series <INCLUDE_SERIES>\n.*\n\s*\[default: true\]")
                    .unwrap()
                    .and(
                        is_match(r"--include-episode <INCLUDE_EPISODE>\n.*\n\s*\[default: true\]")
                            .unwrap(),
                    ),
            );
    }
}

#[test]
fn queue_remove_help_states_the_change_category_rule() {
    sonarr()
        .args(["queue", "delete", "--help"])
        .assert()
        .success()
        .stdout(contains("--change-category").and(contains("--remove-from-client false")));
}

#[test]
fn naming_examples_help_states_the_id_rule() {
    sonarr()
        .args(["settings", "naming-examples", "--help"])
        .assert()
        .success()
        .stdout(
            contains("--id")
                .and(contains("--standard-episode-format"))
                .and(contains("non-zero"))
                .and(contains("settings get naming")),
        );
}

#[test]
fn calendar_help_shows_include_series_default() {
    sonarr()
        .args(["calendar", "list", "--help"])
        .assert()
        .success()
        .stdout(
            is_match(r"--include-series <INCLUDE_SERIES>\n.*\n\s*\[default: true\]")
                .unwrap()
                .and(contains("--tag"))
                .and(contains("--include-episode-file"))
                .and(contains("--include-episode-images")),
        );
}

#[test]
fn calendar_defaults_embed_series_and_send_nothing_new() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/calendar", 200, json!([]));

    sonarr()
        .against(&memory)
        .args(["calendar", "list"])
        .assert()
        .success()
        .stdout(contains("No episodes in this window."));
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/calendar");
    assert_eq!(values(&request, "includeSeries"), ["true"]);
    assert_eq!(values(&request, "unmonitored"), ["false"]);
    for key in ["tags", "includeEpisodeFile", "includeEpisodeImages"] {
        assert_eq!(values(&request, key), Vec::<&str>::new(), "{key}");
    }
}

#[test]
fn calendar_sends_tags_comma_joined_and_include_flags() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/calendar", 200, json!([]));

    sonarr()
        .against(&memory)
        .args([
            "calendar",
            "list",
            "--tag",
            "1",
            "--tag",
            "anime",
            "--include-series",
            "false",
            "--include-episode-file",
            "--include-episode-images",
        ])
        .assert()
        .success();
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/calendar");
    assert_eq!(values(&request, "tags"), ["1,anime"]);
    assert_eq!(values(&request, "includeSeries"), ["false"]);
    assert_eq!(values(&request, "includeEpisodeFile"), ["true"]);
    assert_eq!(values(&request, "includeEpisodeImages"), ["true"]);
}

#[test]
fn queue_list_defaults_embed_series_and_episode_and_send_no_filters() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/queue", 200, empty_page());

    sonarr()
        .against(&memory)
        .args(["queue", "list"])
        .assert()
        .success()
        .stdout(contains("Queue is empty."));
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/queue");
    assert_eq!(values(&request, "includeSeries"), ["true"]);
    assert_eq!(values(&request, "includeEpisode"), ["true"]);
    for key in [
        "seriesIds",
        "includeUnknownSeriesItems",
        "protocol",
        "languages",
        "quality",
        "status",
    ] {
        assert_eq!(values(&request, key), Vec::<&str>::new(), "{key}");
    }
}

#[test]
fn queue_list_sends_every_filter_flag() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/queue", 200, empty_page());

    sonarr()
        .against(&memory)
        .args([
            "queue",
            "list",
            "--series-id",
            "1",
            "--series-id",
            "2",
            "--status",
            "downloading",
            "--status",
            "download-client-unavailable",
            "--protocol",
            "usenet",
            "--language",
            "1",
            "--quality",
            "7",
            "--include-unknown-series-items",
            "--include-series",
            "false",
        ])
        .assert()
        .success();
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/queue");
    assert_eq!(values(&request, "seriesIds"), ["1", "2"]);
    assert_eq!(
        values(&request, "status"),
        ["downloading", "downloadClientUnavailable"]
    );
    assert_eq!(values(&request, "protocol"), ["usenet"]);
    assert_eq!(values(&request, "languages"), ["1"]);
    assert_eq!(values(&request, "quality"), ["7"]);
    assert_eq!(values(&request, "includeUnknownSeriesItems"), ["true"]);
    assert_eq!(values(&request, "includeSeries"), ["false"]);
    assert_eq!(values(&request, "includeEpisode"), ["true"]);
}

#[test]
fn history_list_sends_event_type_codes_and_include_false() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/history", 200, empty_page());

    sonarr()
        .against(&memory)
        .args([
            "history",
            "list",
            "--event-type",
            "grabbed",
            "--event-type",
            "download-failed",
            "--download-id",
            "abc",
            "--include-series",
            "false",
        ])
        .assert()
        .success();
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/history");
    assert_eq!(values(&request, "eventType"), ["1", "4"]);
    assert_eq!(values(&request, "downloadId"), ["abc"]);
    assert_eq!(values(&request, "includeSeries"), ["false"]);
    assert_eq!(values(&request, "includeEpisode"), ["true"]);
}

#[test]
fn queue_get_embeds_series_and_episode_and_renders_the_episode_line() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/queue/status",
        200,
        json!({"totalCount": 1, "count": 1}),
    );
    memory.respond(
        Method::GET,
        "/api/v3/queue",
        200,
        json!({
            "page": 1,
            "pageSize": 1,
            "totalRecords": 1,
            "records": [{
                "id": 42,
                "title": "The.Mandalorian.S02E05.1080p",
                "seriesId": 7,
                "episodeId": 305,
                "series": {"id": 7, "title": "The Mandalorian"},
                "episode": {"id": 305, "seasonNumber": 2, "episodeNumber": 5, "title": "The Jedi"}
            }]
        }),
    );

    sonarr()
        .against(&memory)
        .args(["queue", "get", "42"])
        .assert()
        .success()
        .stdout(
            contains("Episode")
                .and(contains("The Mandalorian"))
                .and(contains("S02E05"))
                .and(contains("The Jedi")),
        );
    let pages: Vec<Recorded> = memory
        .requests()
        .into_iter()
        .filter(|request| request.path == "/api/v3/queue")
        .collect();
    let [page] = pages.as_slice() else {
        panic!("expected one queue page request, got {pages:#?}");
    };
    assert_eq!(values(page, "includeSeries"), ["true"]);
    assert_eq!(values(page, "includeEpisode"), ["true"]);
}

#[test]
fn queue_remove_change_category_sends_change_category() {
    for (remove, change) in [("false", "true"), ("true", "false")] {
        let memory = memory();
        memory.respond_with(Method::DELETE, "/api/v3/queue/{id}", Canned::text(200, ""));

        sonarr()
            .against(&memory)
            .args([
                "queue",
                "delete",
                "5",
                "--remove-from-client",
                remove,
                "--change-category",
                change,
            ])
            .assert()
            .success();
        let request = only_request(&memory);
        assert_eq!(request.path, "/api/v3/queue/5");
        assert_eq!(values(&request, "removeFromClient"), [remove]);
        assert_eq!(values(&request, "changeCategory"), [change]);
    }
}

#[test]
fn queue_remove_without_change_category_omits_it() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/queue/{id}", Canned::text(200, ""));

    sonarr()
        .against(&memory)
        .args(["queue", "delete", "5"])
        .assert()
        .success();
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/queue/5");
    assert_eq!(values(&request, "removeFromClient"), Vec::<&str>::new());
    assert_eq!(values(&request, "changeCategory"), Vec::<&str>::new());
}

#[test]
fn naming_examples_sends_the_candidate_flags() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/config/naming/examples",
        200,
        json!({"singleEpisodeExample": "The Series Title's! (2010) - 01"}),
    );

    sonarr()
        .against(&memory)
        .args([
            "--output",
            "json",
            "settings",
            "naming-examples",
            "--id",
            "1",
            "--rename-episodes",
            "true",
            "--standard-episode-format",
            "{Series Title} - {episode:00}",
        ])
        .assert()
        .success()
        .stdout(contains("The Series Title's! (2010) - 01"));
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/config/naming/examples");
    assert_eq!(values(&request, "id"), ["1"]);
    assert_eq!(values(&request, "renameEpisodes"), ["true"]);
    assert_eq!(
        values(&request, "standardEpisodeFormat"),
        ["{Series Title} - {episode:00}"]
    );
    assert_eq!(values(&request, "dailyEpisodeFormat"), Vec::<&str>::new());
}

#[test]
fn episodes_list_without_a_filter_returns_sonarrs_error() {
    let memory = memory();
    memory.respond_with(
        Method::GET,
        "/api/v3/episode",
        Canned::text(400, "seriesId or episodeIds must be provided"),
    );

    sonarr()
        .against(&memory)
        .args(["episodes", "list"])
        .assert()
        .failure()
        .stderr(
            contains("Sonarr API request failed with status 400")
                .and(contains("seriesId or episodeIds must be provided").not()),
        );
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/episode");
    assert_eq!(values(&request, "seriesId"), Vec::<&str>::new());
}

#[test]
fn queue_grab_bulk_posts_ids_and_prints_receipt() {
    let memory = memory();
    memory.respond_with(
        Method::POST,
        "/api/v3/queue/grab/bulk",
        Canned::text(200, ""),
    );

    sonarr()
        .against(&memory)
        .args(["queue", "bulk-grab", "3", "4"])
        .assert()
        .success()
        .stdout(
            is_match(r"bulk-grab\s*\S\s*4\s*\S\s*2\b")
                .unwrap()
                .and(contains("Queue Item ID")),
        );
    assert_eq!(sent(&memory), ["POST /api/v3/queue/grab/bulk"]);
    assert_eq!(json_body(&only_request(&memory))["ids"], json!([3, 4]));
}
