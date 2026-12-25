//! The library entry points, run in-process with injected streams and environment.

use std::process::ExitCode;

use serde_json::json;
use sonarr_cli::Stdio;
use sonarr_core::Method;
use sonarr_core::env::MapEnv;
use sonarr_core::testing::InMemory;
use wiremock::matchers::{method, path};
use wiremock::{Mock, ResponseTemplate};

use crate::common::{Failing, MISSING_CONFIG, Run, client_for, memory, mock_server};

/// An environment whose config file does not exist and that sets nothing else.
fn missing_config() -> MapEnv {
    MapEnv::new().with("SONARR_CONFIG", MISSING_CONFIG)
}

fn run_with(env: &MapEnv, argv: &[&str], stdin: &str) -> Run {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = sonarr_cli::run_with_env(argv, env, &mut out, &mut err, &mut stdin.as_bytes());
    Run {
        code,
        out: String::from_utf8_lossy(&out).into_owned(),
        err: String::from_utf8_lossy(&err).into_owned(),
    }
}

// Starting a runtime inside this one would panic, so completions must start none.
#[tokio::test(flavor = "current_thread")]
async fn completions_start_no_runtime() {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = sonarr_cli::run(
        ["sonarr", "completions", "bash"],
        &mut out,
        &mut err,
        &mut std::io::empty(),
    );
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(String::from_utf8(out).unwrap().contains("_sonarr()"));
    assert_eq!(String::from_utf8_lossy(&err), "");
}

#[test]
fn status_refuses_unknown_core_keys_and_accepts_them_under_mcp() {
    let (runtime, server) = mock_server();
    runtime.block_on(async {
        Mock::given(method("GET"))
            .and(path("/api/v3/system/status"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"appName": "Sonarr"})))
            .mount(&server)
            .await;
    });
    let file = tempfile::NamedTempFile::new().unwrap();
    let env = MapEnv::new()
        .with("SONARR_CONFIG", file.path().to_str().unwrap())
        .with("SONARR_BASE_URL", server.uri())
        .with("SONARR_API_KEY", "test-key");
    let argv = ["sonarr", "--output", "json", "status"];
    std::fs::write(file.path(), "[http]\nconnect_timeout_secs = 10").unwrap();
    let refused = run_with(&env, &argv, "");
    let refused_requests = runtime.block_on(server.received_requests()).unwrap();
    assert_eq!(refused.code, ExitCode::FAILURE, "{refused_requests:?}");
    assert!(
        refused.err.contains("connect_timeout_secs"),
        "{}",
        refused.err
    );
    assert!(refused_requests.is_empty());

    std::fs::write(file.path(), "[mcp]\nconnect_timeout_secs = 10").unwrap();
    let accepted = run_with(&env, &argv, "");
    assert_eq!(accepted.code, ExitCode::SUCCESS, "{}", accepted.err);
    let requests = runtime.block_on(server.received_requests()).unwrap();
    assert!(
        requests.iter().any(|request| request.method == Method::GET
            && request.url.path() == "/api/v3/system/status")
    );
}

#[test]
fn invalid_json_input_fails_before_config_is_read() {
    let run = run_with(
        &missing_config(),
        &["sonarr", "delay-profiles", "create", "-"],
        "{not json",
    );
    assert_eq!(run.code, ExitCode::FAILURE);
    assert_eq!(run.out, "");
    assert!(
        run.err
            .starts_with("sonarr: stdin: invalid delay profile JSON: "),
        "{}",
        run.err
    );
}

#[test]
fn valid_json_input_reaches_the_config_from_the_injected_environment() {
    let run = run_with(
        &missing_config(),
        &["sonarr", "delay-profiles", "create", "-"],
        r#"{"order": 1}"#,
    );
    assert_eq!(run.code, ExitCode::FAILURE);
    assert_eq!(run.out, "");
    assert!(
        run.err.starts_with("sonarr: no API key configured"),
        "{}",
        run.err
    );
}

#[test]
fn usage_errors_exit_two_on_the_error_stream() {
    let run = run_with(&missing_config(), &["sonarr", "no-such-command"], "");
    assert_eq!(run.code, ExitCode::from(2));
    assert_eq!(run.out, "");
    assert!(run.err.contains("unrecognized subcommand"), "{}", run.err);
}

#[test]
fn no_args_prints_short_help_to_stderr_and_exits_two() {
    let run = run_with(&missing_config(), &["sonarr"], "");
    assert_eq!(run.code, ExitCode::from(2));
    assert_eq!(run.out, "");
    assert!(run.err.contains("Usage: sonarr"), "{}", run.err);
    assert!(run.err.contains("Commands:"), "{}", run.err);
    assert!(run.err.contains("Global options:"), "{}", run.err);
}

#[test]
fn help_goes_to_the_output_stream() {
    let run = run_with(&missing_config(), &["sonarr", "--help"], "");
    assert_eq!(run.code, ExitCode::SUCCESS);
    assert!(run.out.contains("Usage: sonarr"), "{}", run.out);
    assert_eq!(run.err, "");
}

#[test]
fn a_usage_error_into_a_closed_pipe_exits_quietly() {
    for (kind, expected) in [
        (std::io::ErrorKind::BrokenPipe, ExitCode::SUCCESS),
        (std::io::ErrorKind::StorageFull, ExitCode::FAILURE),
    ] {
        let code = sonarr_cli::run_with_env(
            ["sonarr", "no-such-command"],
            &missing_config(),
            &mut Vec::new(),
            &mut Failing(kind),
            &mut std::io::empty(),
        );
        assert_eq!(code, expected, "{kind:?}");
    }
}

#[test]
fn a_command_for_sonarr_installs_the_log_subscriber() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/tag", 200, json!([]));
    let run = run_in_memory(&memory, &["sonarr", "tags", "list"]);
    assert_eq!(run.code, ExitCode::SUCCESS, "{}", run.err);
    assert!(tracing::dispatcher::has_been_set());
}

#[test]
fn the_command_tree_is_the_sonarr_binary() {
    let command = sonarr_cli::command();
    assert_eq!(command.get_name(), "sonarr");
    assert!(command.find_subcommand("completions").is_some());
}

/// What an in-process run against an [`InMemory`] Sonarr wrote and returned.
fn run_in_memory(memory: &InMemory, argv: &[&str]) -> Run {
    run_in_memory_with(memory, &MapEnv::new(), argv)
}

/// [`run_in_memory`] with presentation variables from `env`.
fn run_in_memory_with(memory: &InMemory, env: &MapEnv, argv: &[&str]) -> Run {
    let client = client_for(memory);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = sonarr_cli::run_with_client(
        argv,
        env,
        client,
        Stdio {
            out: &mut out,
            err: &mut err,
            stdin: &mut std::io::empty(),
        },
    );
    Run {
        code,
        out: String::from_utf8_lossy(&out).into_owned(),
        err: String::from_utf8_lossy(&err).into_owned(),
    }
}

#[test]
fn csv_quotes_a_carriage_return() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/tag",
        200,
        json!([{"id": 1, "label": "a\rb"}]),
    );
    let run = run_in_memory(&memory, &["sonarr", "--output", "csv", "tags", "list"]);
    assert_eq!(run.code, ExitCode::SUCCESS, "{}", run.err);
    assert!(run.out.contains("1,\"a\rb\""), "{:?}", run.out);
}

#[test]
fn a_table_or_csv_of_a_schema_is_refused_before_any_request() {
    for format in ["csv", "table"] {
        let memory = memory();
        let run = run_in_memory(
            &memory,
            &["sonarr", "--output", format, "custom-formats", "schema"],
        );
        assert_eq!(run.code, ExitCode::from(2), "{format}");
        assert_eq!(run.out, "");
        assert_eq!(
            run.err,
            format!(
                "sonarr: this command prints only JSON; use --output json instead of --output {format}\n"
            )
        );
        assert!(memory.requests().is_empty(), "{format}");
    }
}

#[test]
fn a_schema_prints_json_without_an_output_flag() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/customformat/schema",
        200,
        json!([{"implementation": "ReleaseTitleSpecification"}]),
    );
    let run = run_in_memory(&memory, &["sonarr", "custom-formats", "schema"]);
    assert_eq!(run.code, ExitCode::SUCCESS, "{}", run.err);
    let printed: serde_json::Value = serde_json::from_str(&run.out).unwrap();
    assert_eq!(
        printed,
        json!([{"implementation": "ReleaseTitleSpecification"}])
    );
}

#[test]
fn a_failed_provider_test_exits_three() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/{kind}/{id}",
        200,
        json!({"id": 1, "name": "NZBgeek", "implementation": "Newznab", "fields": []}),
    );
    memory.respond(
        Method::POST,
        "/api/v3/{kind}/test",
        400,
        json!([
            {"propertyName": "ApiKey", "errorMessage": "Invalid API Key", "severity": "error"}
        ]),
    );
    let run = run_in_memory(
        &memory,
        &["sonarr", "--output", "json", "indexers", "test", "1"],
    );
    assert_eq!(run.code, ExitCode::from(3));
    let printed: serde_json::Value = serde_json::from_str(&run.out).unwrap();
    assert_eq!(printed["isValid"], false);
    assert_eq!(run.err, "sonarr: indexer 1 failed its test\n");
}

#[test]
fn a_passing_provider_test_exits_zero() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/{kind}/{id}",
        200,
        json!({"id": 1, "name": "NZBgeek", "implementation": "Newznab", "fields": []}),
    );
    memory.respond(Method::POST, "/api/v3/{kind}/test", 200, json!({}));
    let run = run_in_memory(&memory, &["sonarr", "indexers", "test", "1"]);
    assert_eq!(run.code, ExitCode::SUCCESS, "{}", run.err);
    assert_eq!(run.err, "");
}

#[test]
fn health_errors_exit_three_and_warnings_do_not() {
    for (kind, code, err) in [
        (
            "error",
            ExitCode::from(3),
            "sonarr: Sonarr reports 1 health check error(s)\n",
        ),
        ("warning", ExitCode::SUCCESS, ""),
    ] {
        let memory = memory();
        memory.respond(
            Method::GET,
            "/api/v3/health",
            200,
            json!([{"source": "IndexerCheck", "type": kind, "message": "No indexers"}]),
        );
        let run = run_in_memory(&memory, &["sonarr", "system", "health"]);
        assert_eq!(run.code, code, "{kind}");
        assert!(run.out.contains("No indexers"), "{}", run.out);
        assert_eq!(run.err, err, "{kind}");
    }
}

#[test]
fn a_queued_command_exits_four_with_a_queued_receipt() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/command",
        201,
        json!({"id": 12, "name": "RssSync", "status": "queued"}),
    );
    let run = run_in_memory(
        &memory,
        &["sonarr", "--output", "json", "commands", "rss-sync"],
    );
    assert_eq!(run.code, ExitCode::from(4));
    let printed: serde_json::Value = serde_json::from_str(&run.out).unwrap();
    assert_eq!(
        printed,
        json!({"operation": "rss-sync", "commandIds": [12], "count": 1, "queued": true})
    );
    assert_eq!(
        run.err,
        "sonarr: Sonarr queued command 12; follow it with `sonarr commands get 12`\n"
    );
}

#[test]
fn commands_run_exits_four_with_a_queued_receipt() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/command",
        201,
        json!({"id": 13, "name": "RssSync", "status": "queued"}),
    );
    let run = run_in_memory(
        &memory,
        &[
            "sonarr", "--yes", "--output", "json", "commands", "run", "RssSync",
        ],
    );
    assert_eq!(run.code, ExitCode::from(4));
    let printed: serde_json::Value = serde_json::from_str(&run.out).unwrap();
    assert_eq!(printed["queued"], true);
    assert_eq!(printed["commandIds"], json!([13]));
}

#[test]
fn a_closed_stdout_pipe_exits_zero_with_nothing_on_stderr() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/tag",
        200,
        json!([{"id": 1, "label": "anime"}]),
    );
    let client = client_for(&memory);
    let mut err = Vec::new();
    let code = sonarr_cli::run_with_client(
        ["sonarr", "tags", "list"],
        &MapEnv::new(),
        client,
        Stdio {
            out: &mut Failing(std::io::ErrorKind::BrokenPipe),
            err: &mut err,
            stdin: &mut std::io::empty(),
        },
    );
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(String::from_utf8_lossy(&err), "");
}

#[test]
fn a_failed_request_prints_what_sonarr_said_once() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/tag",
        500,
        json!({"message": "database is locked", "description": "at Foo()"}),
    );
    let run = run_in_memory(&memory, &["sonarr", "tags", "list"]);
    assert_eq!(run.code, ExitCode::FAILURE);
    assert_eq!(
        run.err,
        "sonarr: Sonarr API request failed with status 500: database is locked\n"
    );
}

#[test]
fn an_unreadable_config_file_prints_its_cause_once() {
    let dir = tempfile::tempdir().unwrap();
    let env = MapEnv::new().with("SONARR_CONFIG", dir.path().to_str().unwrap());
    let run = run_with(&env, &["sonarr", "tags", "list"], "");
    assert_eq!(run.code, ExitCode::FAILURE);
    let lines: Vec<&str> = run.err.lines().collect();
    assert_eq!(lines.len(), 2, "{}", run.err);
    assert!(
        lines[0].starts_with("sonarr: cannot read config file "),
        "{}",
        run.err
    );
    assert!(lines[1].starts_with("  caused by: "), "{}", run.err);
}

#[test]
fn colour_is_off_for_a_captured_stream_and_forced_by_clicolor_force() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/rootfolder/{id}",
        200,
        json!({"id": 1, "path": "/tv", "accessible": true, "freeSpace": 100}),
    );
    let argv = ["sonarr", "root-folders", "get", "1"];
    let plain = run_in_memory(&memory, &argv);
    assert!(plain.out.contains("/tv"), "{:?}", plain.out);
    assert!(!plain.out.contains('\u{1b}'), "{:?}", plain.out);
    let forced = run_in_memory_with(&memory, &MapEnv::new().with("CLICOLOR_FORCE", "1"), &argv);
    assert!(forced.out.contains('\u{1b}'), "{:?}", forced.out);
    let refused = run_in_memory_with(
        &memory,
        &MapEnv::new()
            .with("CLICOLOR_FORCE", "1")
            .with("NO_COLOR", "1"),
        &argv,
    );
    assert!(!refused.out.contains('\u{1b}'), "{:?}", refused.out);
}

#[test]
fn tz_utc_shows_instants_in_utc() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/command/{id}",
        200,
        json!({"id": 4, "name": "RssSync", "status": "completed", "queued": "2026-01-14T04:29:53Z"}),
    );
    let run = run_in_memory_with(
        &memory,
        &MapEnv::new().with("TZ", "UTC"),
        &["sonarr", "commands", "get", "4"],
    );
    assert!(run.out.contains("2026-01-14 04:29"), "{}", run.out);
}
