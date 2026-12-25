use sonarr_core::models::LinkedId;
use sonarr_core::testing::{InMemory, Recorded};
use sonarr_core::{Error, SecretString, SonarrClient};
use wiremock::{MockServer, Request};

/// The API key every test client sends.
pub(crate) const API_KEY: &str = "test-key";

/// A client answered by `memory`.
#[expect(
    clippy::expect_used,
    reason = "an in-memory client has a valid default base URL and API key"
)]
pub(crate) fn client_for(memory: &InMemory) -> SonarrClient {
    SonarrClient::builder()
        .in_memory(memory.clone())
        .api_key(SecretString::from(API_KEY))
        .build()
        .expect("an in-memory client builds")
}

/// A client sending to the server at `url`, such as a `wiremock` server.
#[expect(
    clippy::expect_used,
    reason = "every test passes a server URI, which is a valid base URL"
)]
pub(crate) fn client_for_url(url: &str) -> SonarrClient {
    SonarrClient::builder()
        .base_url(url)
        .api_key(SecretString::from(API_KEY))
        .build()
        .expect("a client for a test server builds")
}

/// Every request `server` received.
#[expect(
    clippy::expect_used,
    reason = "every test server is started with request recording on"
)]
pub(crate) async fn received(server: &MockServer) -> Vec<Request> {
    server
        .received_requests()
        .await
        .expect("request recording is on")
}

/// The directory of the shared fixtures, one subdirectory per API version.
pub(crate) const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

/// The `version` fixture `name`, such as `fixture("v3", "parse")`.
#[expect(
    clippy::expect_used,
    reason = "every fixture name a test passes is a checked-in JSON file"
)]
pub(crate) fn fixture(version: &str, name: &str) -> serde_json::Value {
    let path = format!("{FIXTURES}/{version}/{name}.json");
    let text = std::fs::read_to_string(&path).expect("the fixture exists");
    serde_json::from_str(&text).expect("the fixture is JSON")
}

/// An in-memory transport for request tests.
pub(crate) fn memory() -> InMemory {
    InMemory::new()
}

/// An in-memory transport for tests of responses from a newer or misbehaving
/// server, such as unknown enum values, mistyped values, or nulls.
pub(crate) fn off_schema_memory() -> InMemory {
    InMemory::new()
}

/// The one request `memory` recorded.
#[expect(
    clippy::panic,
    reason = "a test that expects one request fails when there are more or fewer"
)]
pub(crate) fn only_request(memory: &InMemory) -> Recorded {
    let requests = memory.requests();
    let [request] = <[Recorded; 1]>::try_from(requests.clone())
        .unwrap_or_else(|_| panic!("expected one request, got {requests:#?}"));
    request
}

/// A test id of whichever id type the call site expects.
#[expect(
    clippy::expect_used,
    reason = "test ids are positive literals, which every id type accepts"
)]
pub(crate) fn id<T: TryFrom<i32, Error = Error>>(value: i32) -> T {
    T::try_from(value).expect("a positive test id")
}

/// A test id in a field that points at another record.
pub(crate) fn linked<T: TryFrom<i32, Error = Error>>(value: i32) -> LinkedId<T> {
    LinkedId::Id(id(value))
}

/// Test ids of whichever id type the call site expects.
pub(crate) fn ids<T: TryFrom<i32, Error = Error>, const N: usize>(values: [i32; N]) -> Vec<T> {
    values.into_iter().map(id).collect()
}

/// Runs the ignored test `name` alone in a fresh process of this test
/// binary, whose environment holds only `vars` and, under coverage, the
/// profile file the run writes to, and asserts it passed.
#[expect(
    clippy::expect_used,
    reason = "the running test binary can always be found and spawned again"
)]
pub(crate) fn run_alone(name: &str, vars: &[(&str, &str)]) {
    let mut child =
        std::process::Command::new(std::env::current_exe().expect("the test binary has a path"));
    child
        .args(["--exact", name, "--ignored", "--nocapture"])
        .env_clear()
        .envs(vars.iter().copied());
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        child.env("LLVM_PROFILE_FILE", profile);
    }
    let output = child.output().expect("the test binary runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{name} failed:\n{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout.contains("1 passed"), "{stdout}");
}
