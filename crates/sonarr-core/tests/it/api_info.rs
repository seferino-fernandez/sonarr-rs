//! Tests for [`SonarrClient::api_info`], [`SonarrClient::server_info`] and
//! v3-only request routing.

use std::time::Duration;

use crate::common::{client_for, client_for_url, fixture, memory, only_request};
use sonarr_core::testing::{Canned, InMemory};
use sonarr_core::{Error, Method, ServerInfo};

/// What a v5 server reports from `GET /api`.
fn v5_preferring() -> serde_json::Value {
    serde_json::json!({"current": "v5", "deprecated": ["v3"]})
}

/// What a v4 server reports from `GET /api`.
fn v3_current() -> serde_json::Value {
    serde_json::json!({"current": "v3", "deprecated": []})
}

/// `GET /api` answering `body` with an `X-Application-Version` of `version`.
fn api_with_version(version: &str, body: &serde_json::Value) -> Canned {
    Canned::json(200, body).header("X-Application-Version", version)
}

/// Queues `GET /api/v3/system/status` answering with `version`.
#[expect(
    clippy::indexing_slicing,
    reason = "the fixture is a JSON object, so indexing it inserts rather than panics"
)]
fn respond_status(memory: &InMemory, version: &str) {
    let mut status = fixture("v3", "system_status");
    status["version"] = serde_json::json!(version);
    memory.respond(Method::GET, "/api/v3/system/status", 200, status);
}

/// The paths `memory` saw requests for, oldest first.
fn paths(memory: &InMemory) -> Vec<String> {
    memory.requests().into_iter().map(|r| r.path).collect()
}

#[tokio::test]
async fn api_info_sends_get_api_and_parses_a_v5_preferring_body() {
    let memory = memory();
    memory.respond(Method::GET, "/api", 200, v5_preferring());

    let info = client_for(&memory).system().api_info().await.unwrap();
    assert_eq!(info.current, Some("v5".to_owned()));
    assert_eq!(info.deprecated, Some(vec!["v3".to_owned()]));
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::GET, "/api")
    );
}

#[tokio::test]
async fn api_info_parses_a_v3_current_body() {
    let memory = memory();
    memory.respond(Method::GET, "/api", 200, v3_current());

    let info = client_for(&memory).system().api_info().await.unwrap();
    assert_eq!(info.current, Some("v3".to_owned()));
    assert_eq!(info.deprecated, Some(Vec::new()));
    assert_eq!(only_request(&memory).path, "/api");
}

#[tokio::test]
async fn api_info_maps_429_to_rate_limited_with_retry_after() {
    let memory = memory();
    memory.respond_with(
        Method::GET,
        "/api",
        Canned::text(429, "").header("Retry-After", "7"),
    );

    let err = client_for(&memory).system().api_info().await.unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after, .. } if retry_after == Duration::from_secs(7)
        ),
        "{err:?}"
    );
    assert_eq!(paths(&memory), ["/api"]);
}

#[tokio::test]
async fn server_info_takes_app_version_from_the_header_and_requests_api_once_across_calls_and_clones()
 {
    let memory = memory();
    memory.respond_with(
        Method::GET,
        "/api",
        api_with_version("5.0.0.3001", &v5_preferring()),
    );
    respond_status(&memory, "unused");

    let client = client_for(&memory);
    let expected = ServerInfo {
        app_version: Some("5.0.0.3001".to_owned()),
        api_current: Some("v5".to_owned()),
        api_deprecated: vec!["v3".to_owned()],
    };
    assert_eq!(client.system().server_info().await.unwrap(), expected);
    assert_eq!(client.system().server_info().await.unwrap(), expected);
    assert_eq!(
        client.clone().system().server_info().await.unwrap(),
        expected
    );
    assert_eq!(paths(&memory), ["/api"]);
}

#[tokio::test]
async fn server_info_falls_back_to_system_status_version_when_the_header_is_absent() {
    let memory = memory();
    memory.respond(Method::GET, "/api", 200, v3_current());
    respond_status(&memory, "4.0.18.2971");

    let info = client_for(&memory).system().server_info().await.unwrap();
    assert_eq!(
        info,
        ServerInfo {
            app_version: Some("4.0.18.2971".to_owned()),
            api_current: Some("v3".to_owned()),
            api_deprecated: Vec::new(),
        }
    );
    assert_eq!(paths(&memory), ["/api", "/api/v3/system/status"]);
}

#[tokio::test]
async fn server_info_on_api_500_returns_unknown_current_without_error_and_a_later_call_retries() {
    let memory = memory();
    memory.respond_with(Method::GET, "/api", Canned::text(500, "boom"));
    respond_status(&memory, "4.0.18.2971");

    let client = client_for(&memory);
    let expected = ServerInfo {
        app_version: Some("4.0.18.2971".to_owned()),
        api_current: None,
        api_deprecated: Vec::new(),
    };
    assert_eq!(client.system().server_info().await.unwrap(), expected);
    assert_eq!(client.system().server_info().await.unwrap(), expected);
    assert_eq!(
        paths(&memory),
        [
            "/api",
            "/api/v3/system/status",
            "/api",
            "/api/v3/system/status"
        ]
    );
}

#[tokio::test]
async fn server_info_after_a_failed_detection_caches_the_next_success() {
    let memory = memory();
    memory.respond_with(Method::GET, "/api", Canned::text(503, ""));
    memory.respond_with(
        Method::GET,
        "/api",
        api_with_version("5.0.0.3001", &v5_preferring()),
    );
    respond_status(&memory, "5.0.0.3001");

    let client = client_for(&memory);
    assert_eq!(
        client.system().server_info().await.unwrap().api_current,
        None
    );
    for _ in 0..2 {
        assert_eq!(
            client
                .system()
                .server_info()
                .await
                .unwrap()
                .api_current
                .as_deref(),
            Some("v5")
        );
    }
    assert_eq!(paths(&memory), ["/api", "/api/v3/system/status", "/api"]);
}

#[tokio::test]
async fn server_info_on_an_undecodable_body_returns_unknown_current() {
    let memory = memory();
    memory.respond_with(
        Method::GET,
        "/api",
        Canned::text(200, "<html>not json</html>").header("X-Application-Version", "4.0.18.2971"),
    );
    respond_status(&memory, "4.0.18.2971");

    let info = client_for(&memory).system().server_info().await.unwrap();
    assert_eq!(info.api_current, None);
    assert_eq!(info.app_version.as_deref(), Some("4.0.18.2971"));
    assert_eq!(paths(&memory), ["/api", "/api/v3/system/status"]);
}

#[tokio::test]
async fn server_info_on_a_transport_error_returns_all_unknown() {
    // Bind and drop a listener so the port is known to refuse connections.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);

    let info = client_for_url(&base_url)
        .system()
        .server_info()
        .await
        .unwrap();
    assert_eq!(
        info,
        ServerInfo {
            app_version: None,
            api_current: None,
            api_deprecated: Vec::new(),
        }
    );
}

#[tokio::test]
async fn server_info_propagates_401_and_does_not_cache_it() {
    let memory = memory();
    memory.respond_with(Method::GET, "/api", Canned::text(401, ""));
    respond_status(&memory, "unused");

    let client = client_for(&memory);
    for _ in 0..2 {
        let err = client.system().server_info().await.unwrap_err();
        assert!(matches!(err, Error::Authentication(_)), "{err:?}");
    }
    assert_eq!(paths(&memory), ["/api", "/api"]);
}

#[tokio::test]
async fn server_info_propagates_429_as_rate_limited() {
    let memory = memory();
    memory.respond_with(
        Method::GET,
        "/api",
        Canned::text(429, "").header("Retry-After", "12"),
    );
    respond_status(&memory, "unused");

    let err = client_for(&memory)
        .system()
        .server_info()
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after, .. } if retry_after == Duration::from_secs(12)
        ),
        "{err:?}"
    );
    assert_eq!(paths(&memory), ["/api"]);
}

#[tokio::test]
async fn a_v5_preferring_server_still_gets_api_v3_requests() {
    let memory = memory();
    memory.respond_with(
        Method::GET,
        "/api",
        api_with_version("5.0.0.3001", &v5_preferring()),
    );
    memory.respond(Method::GET, "/api/v3/series", 200, serde_json::json!([]));

    let client = client_for(&memory);
    let info = client.system().server_info().await.unwrap();
    assert_eq!(info.api_current.as_deref(), Some("v5"));
    assert_eq!(
        client.series().list(None, None).await.unwrap(),
        [] as [sonarr_core::models::SeriesResource; 0]
    );
    assert_eq!(paths(&memory), ["/api", "/api/v3/series"]);
}
