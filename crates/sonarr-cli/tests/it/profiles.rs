//! Profile, update and health commands: each sends its one request and
//! prints what Sonarr answered.

use predicates::str::contains;
use serde_json::{Value, json};
use sonarr_core::Method;

use crate::common::memory;
use crate::common::{json_body, only_request, sonarr};

/// A command, the input it reads, the response it is answered with and
/// the request it must send.
struct Case {
    argv: &'static [&'static str],
    stdin: &'static str,
    method: Method,
    route: &'static str,
    answer: Value,
    path: &'static str,
}

/// A command that reads no input.
fn case(
    argv: &'static [&'static str],
    method: Method,
    route: &'static str,
    answer: Value,
    path: &'static str,
) -> Case {
    Case {
        argv,
        stdin: "",
        method,
        route,
        answer,
        path,
    }
}

/// A record the commands print, marked so the output can be found.
fn record(id: i32) -> Value {
    json!({"id": id, "name": "printed-marker", "order": id, "label": "printed-marker"})
}

/// Runs `case` with JSON output and asserts its one request and that the
/// answer reached the output.
#[expect(
    clippy::panic,
    reason = "output that is not JSON fails the case and shows the text"
)]
fn assert_case(case: &Case) {
    let memory = memory();
    memory.respond(case.method.clone(), case.route, 200, case.answer.clone());
    let output = sonarr()
        .against(&memory)
        .args(["--output", "json"])
        .args(case.argv)
        .write_stdin(case.stdin)
        .output();
    let request = only_request(&memory);
    assert_eq!(
        (&request.method, request.path.as_str()),
        (&case.method, case.path),
        "{:?}",
        case.argv
    );
    let printed: Value = serde_json::from_str(&output.out)
        .unwrap_or_else(|error| panic!("{:?}: {error}: {}", case.argv, output.out));
    let expected = if case.method == Method::DELETE {
        json!("delete")
    } else {
        json!("printed-marker")
    };
    assert!(
        printed
            .to_string()
            .contains(expected.as_str().unwrap_or_default()),
        "{:?}: {printed}",
        case.argv
    );
}

#[test]
fn delay_profile_commands_send_their_request_and_print_the_answer() {
    for case in [
        case(
            &["delay-profiles", "list"],
            Method::GET,
            "/api/v3/delayprofile",
            json!([record(2)]),
            "/api/v3/delayprofile",
        ),
        case(
            &["delay-profiles", "get", "2"],
            Method::GET,
            "/api/v3/delayprofile/{id}",
            record(2),
            "/api/v3/delayprofile/2",
        ),
        case(
            &["delay-profiles", "delete", "2"],
            Method::DELETE,
            "/api/v3/delayprofile/{id}",
            json!({}),
            "/api/v3/delayprofile/2",
        ),
        case(
            &["delay-profiles", "reorder", "2", "--after", "1"],
            Method::PUT,
            "/api/v3/delayprofile/reorder/{id}",
            json!([record(1), record(2)]),
            "/api/v3/delayprofile/reorder/2",
        ),
        Case {
            stdin: r#"{"order": 3}"#,
            ..case(
                &["delay-profiles", "create", "-"],
                Method::POST,
                "/api/v3/delayprofile",
                record(3),
                "/api/v3/delayprofile",
            )
        },
        Case {
            stdin: r#"{"id": 3, "order": 3}"#,
            ..case(
                &["delay-profiles", "update", "-"],
                Method::PUT,
                "/api/v3/delayprofile/{id}",
                record(3),
                "/api/v3/delayprofile/3",
            )
        },
    ] {
        assert_case(&case);
    }
}

#[test]
fn a_reorder_without_after_moves_to_the_top() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/delayprofile/reorder/{id}",
        200,
        json!([record(2)]),
    );
    sonarr()
        .against(&memory)
        .args(["--output", "json", "delay-profiles", "reorder", "2"])
        .assert()
        .success()
        .stdout(contains("printed-marker"));
    let request = only_request(&memory);
    assert!(
        request.query.iter().all(|(key, _)| key != "after"),
        "{:?}",
        request.query
    );
}

#[test]
fn a_created_delay_profile_sends_the_document_read() {
    let memory = memory();
    memory.respond(Method::POST, "/api/v3/delayprofile", 200, record(3));
    sonarr()
        .against(&memory)
        .args(["delay-profiles", "create", "-"])
        .write_stdin(r#"{"order": 3}"#)
        .assert()
        .success();
    assert_eq!(json_body(&only_request(&memory))["order"], 3);
}

#[test]
fn language_profile_commands_send_their_request_and_print_the_answer() {
    for case in [
        case(
            &["language-profiles", "list"],
            Method::GET,
            "/api/v3/languageprofile",
            json!([record(1)]),
            "/api/v3/languageprofile",
        ),
        case(
            &["language-profiles", "get", "1"],
            Method::GET,
            "/api/v3/languageprofile/{id}",
            record(1),
            "/api/v3/languageprofile/1",
        ),
    ] {
        assert_case(&case);
    }
}

#[test]
fn quality_profile_commands_send_their_request_and_print_the_answer() {
    for case in [
        case(
            &["quality-profiles", "list"],
            Method::GET,
            "/api/v3/qualityprofile",
            json!([record(4)]),
            "/api/v3/qualityprofile",
        ),
        case(
            &["quality-profiles", "get", "4"],
            Method::GET,
            "/api/v3/qualityprofile/{id}",
            record(4),
            "/api/v3/qualityprofile/4",
        ),
        case(
            &["quality-profiles", "delete", "4"],
            Method::DELETE,
            "/api/v3/qualityprofile/{id}",
            json!({}),
            "/api/v3/qualityprofile/4",
        ),
        case(
            &["quality-profiles", "schema"],
            Method::GET,
            "/api/v3/qualityprofile/schema",
            record(0),
            "/api/v3/qualityprofile/schema",
        ),
        Case {
            stdin: r#"{"name": "HD"}"#,
            ..case(
                &["quality-profiles", "create", "-"],
                Method::POST,
                "/api/v3/qualityprofile",
                record(5),
                "/api/v3/qualityprofile",
            )
        },
        Case {
            stdin: r#"{"id": 5, "name": "HD"}"#,
            ..case(
                &["quality-profiles", "update", "-"],
                Method::PUT,
                "/api/v3/qualityprofile/{id}",
                record(5),
                "/api/v3/qualityprofile/5",
            )
        },
    ] {
        assert_case(&case);
    }
}

#[test]
fn release_profile_commands_send_their_request_and_print_the_answer() {
    for case in [
        case(
            &["release-profiles", "list"],
            Method::GET,
            "/api/v3/releaseprofile",
            json!([record(6)]),
            "/api/v3/releaseprofile",
        ),
        case(
            &["release-profiles", "get", "6"],
            Method::GET,
            "/api/v3/releaseprofile/{id}",
            record(6),
            "/api/v3/releaseprofile/6",
        ),
        case(
            &["release-profiles", "delete", "6"],
            Method::DELETE,
            "/api/v3/releaseprofile/{id}",
            json!({}),
            "/api/v3/releaseprofile/6",
        ),
        Case {
            stdin: r#"{"name": "x"}"#,
            ..case(
                &["release-profiles", "create", "-"],
                Method::POST,
                "/api/v3/releaseprofile",
                record(7),
                "/api/v3/releaseprofile",
            )
        },
        Case {
            stdin: r#"{"id": 7, "name": "x"}"#,
            ..case(
                &["release-profiles", "update", "-"],
                Method::PUT,
                "/api/v3/releaseprofile/{id}",
                record(7),
                "/api/v3/releaseprofile/7",
            )
        },
    ] {
        assert_case(&case);
    }
}

#[test]
fn updates_list_prints_every_update_in_each_format() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/update",
        200,
        json!([{"version": "4.0.15.2941", "branch": "main", "installed": true, "latest": true}]),
    );
    for format in ["table", "csv", "json"] {
        sonarr()
            .against(&memory)
            .args(["--output", format, "updates", "list"])
            .assert()
            .success()
            .stdout(contains("4.0.15.2941"));
    }
    assert_eq!(memory.requests().len(), 3);
}

#[test]
fn an_empty_update_list_says_so() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/update", 200, json!([]));
    sonarr()
        .against(&memory)
        .args(["updates", "list"])
        .assert()
        .success()
        .stdout(contains("No updates available."));
}

#[test]
fn health_prints_every_check_and_fails_only_on_errors() {
    for (checks, code) in [
        (json!([]), 0),
        (
            json!([{"source": "A", "type": "ok", "message": "fine-marker"}]),
            0,
        ),
        (
            json!([
                {"source": "A", "type": "error", "message": "first-marker"},
                {"source": "B", "type": "error", "message": "second-marker"},
                {"source": "C", "type": "warning", "message": "third-marker"}
            ]),
            3,
        ),
    ] {
        let memory = memory();
        memory.respond(Method::GET, "/api/v3/health", 200, checks.clone());
        let assert = sonarr()
            .against(&memory)
            .args(["--output", "json", "system", "health"])
            .assert()
            .code(code);
        let printed: Value = serde_json::from_str(&assert.get_output().out).unwrap();
        assert_eq!(printed, checks);
        if code == 3 {
            assert_eq!(
                assert.get_output().err,
                "sonarr: Sonarr reports 2 health check error(s)\n"
            );
        }
    }
}
