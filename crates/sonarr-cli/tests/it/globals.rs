//! Names, global options and paging that every command shares.

use std::process::ExitCode;

use serde_json::json;
use sonarr_core::Method;

use crate::common::memory;
use crate::common::{Stdin, mock_server, run, sonarr};

#[test]
fn an_invalid_configured_level_warns_once_and_the_command_still_runs() {
    let (runtime, server) = mock_server();
    runtime.block_on(
        wiremock::Mock::given(wiremock::matchers::path("/api/v3/tag"))
            .respond_with(wiremock::ResponseTemplate::new(200).set_body_json(json!([])))
            .mount(&server),
    );
    let run = sonarr()
        .env("SONARR_BASE_URL", server.uri())
        .env("SONARR_API_KEY", "test-key")
        .env("SONARR_LOG_LEVEL", "bogus")
        .args(["tags", "list"])
        .output();
    assert_eq!(run.code, ExitCode::SUCCESS, "{}", run.err);
    assert_eq!(run.err.matches("warning").count(), 1, "{}", run.err);
    assert!(run.err.starts_with("sonarr: warning: "), "{}", run.err);
    assert!(!run.err.contains("bogus"), "{}", run.err);
}

#[test]
fn config_has_no_server_side_commands() {
    for argv in [
        &["sonarr", "config", "naming"][..],
        &["sonarr", "config", "naming", "get"],
    ] {
        let memory = memory();
        let run = run(&memory, argv, &mut Stdin::piped(""));
        assert_eq!(run.code, ExitCode::from(2), "{argv:?}");
        assert!(
            run.err.contains("unrecognized subcommand 'config'"),
            "{}",
            run.err
        );
        assert_eq!(memory.requests(), []);
    }
}

#[test]
fn a_group_alone_is_a_usage_error() {
    for group in ["backups", "calendar", "settings", "tasks"] {
        let memory = memory();
        let run = run(&memory, &["sonarr", group], &mut Stdin::piped(""));
        assert_eq!(run.code, ExitCode::from(2), "{group}");
        assert_eq!(memory.requests(), [], "{group}");
    }
}

#[test]
fn a_page_size_over_a_thousand_is_refused_before_any_request() {
    for size in ["1001", "0"] {
        let memory = memory();
        let run = run(
            &memory,
            &["sonarr", "history", "list", "--page-size", size],
            &mut Stdin::piped(""),
        );
        assert_eq!(run.code, ExitCode::from(2), "{size}: {}", run.err);
        assert!(run.err.contains("--page-size"), "{}", run.err);
        assert_eq!(memory.requests(), [], "{size}");
    }
}

fn page_query(argv: &[&str]) -> Vec<(String, String)> {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/history",
        200,
        json!({"page": 1, "pageSize": 50, "totalRecords": 0, "records": []}),
    );
    let run = run(&memory, argv, &mut Stdin::piped(""));
    assert_eq!(run.code, ExitCode::SUCCESS, "{}", run.err);
    let mut requests = memory.requests();
    assert_eq!(requests.len(), 1, "{requests:?}");
    requests
        .remove(0)
        .query
        .into_iter()
        .filter(|(key, _)| key == "page" || key == "pageSize")
        .collect()
}

#[test]
fn paging_defaults_to_the_first_page_of_fifty() {
    assert_eq!(
        page_query(&["sonarr", "history", "list"]),
        [
            ("page".to_owned(), "1".to_owned()),
            ("pageSize".to_owned(), "50".to_owned())
        ]
    );
}

#[test]
fn paging_flags_are_sent_as_given() {
    assert_eq!(
        page_query(&[
            "sonarr",
            "history",
            "list",
            "--page",
            "3",
            "--page-size",
            "1000"
        ]),
        [
            ("page".to_owned(), "3".to_owned()),
            ("pageSize".to_owned(), "1000".to_owned())
        ]
    );
}

#[test]
fn output_has_a_short_flag() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/tag",
        200,
        json!([{"id": 1, "label": "a"}]),
    );
    let run = run(
        &memory,
        &["sonarr", "-o", "json", "tags", "list"],
        &mut Stdin::piped(""),
    );
    assert_eq!(run.code, ExitCode::SUCCESS, "{}", run.err);
    let printed: serde_json::Value = serde_json::from_str(&run.out).unwrap();
    assert_eq!(printed, json!([{"id": 1, "label": "a"}]));
}

#[test]
fn a_captured_output_is_still_a_table_by_default() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/tag",
        200,
        json!([{"id": 1, "label": "a"}]),
    );
    let run = run(&memory, &["sonarr", "tags", "list"], &mut Stdin::piped(""));
    assert_eq!(run.code, ExitCode::SUCCESS, "{}", run.err);
    assert!(run.out.contains("Label"), "{}", run.out);
}
