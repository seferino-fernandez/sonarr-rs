//! The real `sonarr` binary: what only its entry point does, the completion
//! registration, and the log lines its process-wide subscriber writes to the
//! process's stderr, a pipe here.

use predicates::str::contains;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::common::MISSING_CONFIG;

async fn tags_server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/tag"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .mount(&server)
        .await;
    server
}

/// The binary with an environment that names only a config file that does
/// not exist and, under coverage, the profile file the run writes to.
fn binary() -> assert_cmd::Command {
    let mut command = assert_cmd::Command::new(env!("CARGO_BIN_EXE_sonarr"));
    command.env_clear().env("SONARR_CONFIG", MISSING_CONFIG);
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command
}

fn sonarr(server: &MockServer) -> assert_cmd::Command {
    let mut command = binary();
    command
        .env("SONARR_BASE_URL", server.uri())
        .env("SONARR_API_KEY", "test-key");
    command
}

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn dynamic_completion_registration() {
    binary()
        .arg("--yes")
        .env("COMPLETE", "bash")
        .assert()
        .success()
        .stdout(contains("COMPLETE"));
}

#[tokio::test(flavor = "multi_thread")]
async fn log_lines_to_a_pipe_carry_no_colour() {
    let server = tags_server().await;
    let output = sonarr(&server)
        .args(["-vvvv", "tags", "list"])
        .output()
        .unwrap();
    let stderr = stderr(&output);
    assert!(output.status.success(), "{stderr}");
    assert!(stderr.contains("sonarr_core"), "no log lines: {stderr}");
    assert!(!stderr.contains("\x1b["), "{stderr:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_configured_level_applies_without_a_flag() {
    let server = tags_server().await;
    let quiet = sonarr(&server).args(["tags", "list"]).output().unwrap();
    assert!(
        !stderr(&quiet).contains("sonarr_core"),
        "{}",
        stderr(&quiet)
    );
    let configured = sonarr(&server)
        .env("SONARR_LOG_LEVEL", "trace")
        .args(["tags", "list"])
        .output()
        .unwrap();
    assert!(
        stderr(&configured).contains("sonarr_core"),
        "{}",
        stderr(&configured)
    );
}
