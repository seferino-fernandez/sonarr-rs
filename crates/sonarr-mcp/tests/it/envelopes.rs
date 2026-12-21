//! The exact `tools/call` results a client receives: a list, a single
//! resource with its secrets masked, an upstream error, an oversized
//! result, a confirmation request and a read-only refusal.

use serde_json::{Value, json};
use sonarr_core::Method;
use sonarr_core::testing::InMemory;
use sonarr_mcp::McpConfig;

use crate::common::memory;
use crate::common::{Client, Mcp, read_only};

/// Two tags, one with a label that needs escaping.
fn tags() -> Value {
    json!([{"id": 7, "label": "weekly"}, {"id": 9, "label": "café \"TV\""}])
}

/// The response to calling `name` with `arguments` over a handler with
/// `settings`, answered by `upstream`, byte for byte as the server wrote
/// it, with any sealed request state, which differs on every call,
/// replaced by `[sealed]`.
async fn envelope(
    upstream: &InMemory,
    settings: McpConfig,
    name: &str,
    arguments: Value,
) -> String {
    let line = Mcp::open(upstream, settings, Client::Eliciting)
        .request_line("tools/call", json!({"name": name, "arguments": arguments}))
        .await;
    let response: Value = serde_json::from_str(&line).unwrap_or_default();
    match response
        .pointer("/result/requestState")
        .and_then(Value::as_str)
    {
        Some(state) => line.replace(state, "[sealed]"),
        None => line,
    }
}

#[tokio::test]
async fn a_list() {
    let upstream = memory();
    upstream.respond(Method::GET, "/api/v3/tag", 200, tags());
    insta::assert_snapshot!(
        envelope(
            &upstream,
            McpConfig::default(),
            "sonarr_list_tags",
            json!({})
        )
        .await
    );
}

#[tokio::test]
async fn a_provider_with_its_secrets_masked() {
    let upstream = memory();
    upstream.respond(
        Method::GET,
        "/api/v3/{kind}/{id}",
        200,
        json!({
            "id": 4, "name": "Newznab", "implementation": "Newznab",
            "fields": [
                {"name": "apiKey", "value": "fixture-provider-key", "privacy": "apiKey"},
                {"name": "baseUrl", "value": "https://indexer.example/api?ApIKey=fixture-query&limit=20#feed"}
            ],
            "extraUrl": "https://tracker.example/PaSsKeY/fixture-path/announce",
            "password": "fixture-password"
        }),
    );
    insta::assert_snapshot!(
        envelope(
            &upstream,
            McpConfig::default(),
            "sonarr_get_provider",
            json!({"kind": "indexer", "id": 4}),
        )
        .await
    );
}

#[tokio::test]
async fn a_config_singleton() {
    let upstream = memory();
    upstream.respond(
        Method::GET,
        "/api/v3/config/naming",
        200,
        json!({
            "id": 1, "renameEpisodes": true, "replaceIllegalCharacters": true,
            "standardEpisodeFormat": "{Series Title} - S{season:00}E{episode:00} - {Episode Title}",
            "seriesFolderFormat": "{Series TitleYear}", "seasonFolderFormat": "Season {season:00}"
        }),
    );
    insta::assert_snapshot!(
        envelope(
            &upstream,
            McpConfig::default(),
            "sonarr_get_settings",
            json!({"section": "naming"}),
        )
        .await
    );
}

#[tokio::test]
async fn an_upstream_validation_error() {
    let upstream = memory();
    upstream.respond(
        Method::POST,
        "/api/v3/tag",
        400,
        json!([{"propertyName": "Label", "errorMessage": "Label must not be empty"}]),
    );
    insta::assert_snapshot!(
        envelope(
            &upstream,
            McpConfig::default(),
            "sonarr_add_tag",
            json!({"label": " "}),
        )
        .await
    );
}

#[tokio::test]
async fn a_result_too_large() {
    let upstream = memory();
    let many: Vec<Value> = (0..4)
        .flat_map(|_| tags().as_array().cloned().unwrap_or_default())
        .collect();
    upstream.respond(Method::GET, "/api/v3/tag", 200, many);
    let mut settings = McpConfig::default();
    settings.max_response_bytes = 300;
    insta::assert_snapshot!(envelope(&upstream, settings, "sonarr_list_tags", json!({})).await);
}

#[tokio::test]
async fn a_confirmation_request() {
    let upstream = memory();
    insta::assert_snapshot!(
        envelope(
            &upstream,
            McpConfig::default(),
            "sonarr_delete_series",
            json!({"id": 7}),
        )
        .await
    );
    assert_eq!(upstream.requests(), []);
}

#[tokio::test]
async fn a_read_only_refusal() {
    let upstream = memory();
    insta::assert_snapshot!(
        envelope(
            &upstream,
            read_only(),
            "sonarr_delete_series",
            json!({"id": 7}),
        )
        .await
    );
    assert_eq!(upstream.requests(), []);
}
