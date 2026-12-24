//! The `sonarr-mcp` binary: its flags, completions, man pages and the
//! configuration failures it reports before serving.

use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;

use crate::common::binary;

#[test]
fn help_lists_verbosity_flags() {
    binary()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("--verbose").and(contains("--quiet")));
}

#[test]
fn completions_generates_static_script() {
    binary()
        .args(["completions", "bash"])
        .assert()
        .success()
        .stdout(contains("sonarr-mcp"));
}

#[test]
fn completions_generates_nushell_script() {
    binary()
        .args(["completions", "nushell"])
        .assert()
        .success()
        .stdout(contains("export extern sonarr-mcp"));
}

#[test]
fn man_generates_pages() {
    let dir = tempfile::tempdir().unwrap();
    binary().arg("man").arg(dir.path()).assert().success();
    assert!(dir.path().join("sonarr-mcp.1").exists());
}

#[test]
fn dynamic_completion_registration() {
    // With COMPLETE set and no completion args, the binary prints its registration script.
    binary()
        .env("COMPLETE", "bash")
        .assert()
        .success()
        .stdout(contains("COMPLETE"));
}

#[test]
fn a_config_failure_prints_the_public_message_and_exits_1() {
    binary()
        .env("SONARR_API_KEY", "test-key")
        .env("SONARR_MCP_READ_ONLY", "SENTINEL")
        .assert()
        .code(1)
        .stdout("")
        .stderr("sonarr-mcp: invalid SONARR_MCP_READ_ONLY: expected true or false\n");
}

#[test]
fn a_missing_api_key_is_a_config_failure() {
    binary()
        .assert()
        .code(1)
        .stderr(contains("sonarr-mcp: no API key configured"));
}

const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}
"#;

#[test]
fn the_server_answers_initialize_on_stdio_and_stops_at_end_of_input() {
    binary()
        .env("SONARR_API_KEY", "test-key")
        .env("RUST_LOG", "off")
        .write_stdin(INITIALIZE)
        .assert()
        .success()
        .stdout(contains(r#""serverInfo""#).and(contains("sonarr-mcp")));
}

#[test]
fn input_that_ends_before_initialize_is_a_server_failure() {
    binary()
        .env("SONARR_API_KEY", "test-key")
        .env("RUST_LOG", "off")
        .write_stdin("")
        .assert()
        .failure()
        .stdout("");
}

#[test]
fn a_first_message_that_is_not_initialize_is_refused_without_repeating_it() {
    binary()
        .env("SONARR_API_KEY", "test-key")
        .write_stdin("{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"token\":\"SENTINEL\"}}\n")
        .assert()
        .failure()
        .stdout("")
        .stderr(
            contains("did not start with an initialize request").and(contains("SENTINEL").not()),
        );
}

/// Tool arguments and results can hold credentials, and the MCP library logs
/// whole messages at `trace`.
#[test]
fn no_log_level_writes_a_tool_message_to_the_log() {
    let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"sonarr_add_tag","arguments":{"label":"sentinel-argument"}}}"#;
    let input = format!(
        "{INITIALIZE}{}\n{call}\n",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#
    );
    for filter in ["trace", "rmcp=trace,rmcp::service=trace,sonarr_mcp=info"] {
        binary()
            .env("SONARR_API_KEY", "sentinel-key")
            .env("SONARR_BASE_URL", "http://127.0.0.1:9")
            .env("RUST_LOG", filter)
            .write_stdin(input.clone())
            .assert()
            .success()
            .stdout(contains("cannot reach Sonarr"))
            .stderr(contains("call_tool").and(contains("sentinel").not()));
    }
}

#[test]
fn a_debug_level_still_logs_the_servers_own_requests() {
    let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"sonarr_list_tags","arguments":{}}}"#;
    binary()
        .env("SONARR_API_KEY", "test-key")
        .env("SONARR_BASE_URL", "http://127.0.0.1:9")
        .env("RUST_LOG", "sonarr_core=trace")
        .write_stdin(format!(
            "{INITIALIZE}{}\n{call}\n",
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#
        ))
        .assert()
        .success()
        .stderr(contains("sonarr_core"));
}
