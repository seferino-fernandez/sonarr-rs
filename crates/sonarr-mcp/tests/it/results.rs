//! What a tool call answers: budgeted results and errors, compact
//! lists, paging defaults and tools that dispatch on an argument.

use serde_json::{Value, json};
use sonarr_core::Method;
use sonarr_core::testing::{InMemory, RecordedBody};
use sonarr_mcp::McpConfig;

use crate::common::memory;
use crate::common::{Client, Mcp};

/// The query of every request `upstream` received.
fn queries(upstream: &InMemory) -> Vec<Vec<(String, String)>> {
    upstream
        .requests()
        .into_iter()
        .map(|recorded| recorded.query)
        .collect()
}

#[tokio::test]
async fn a_70_kib_success_becomes_response_too_large() {
    let upstream = memory();
    let tags: Vec<Value> = (1..=70)
        .map(|id| json!({"id": id, "label": "x".repeat(1024)}))
        .collect();
    upstream.respond(Method::GET, "/api/v3/tag", 200, &tags);
    let call = Mcp::over(&upstream)
        .call("sonarr_list_tags", json!({}))
        .await;
    let body: Value = serde_json::from_str(call.error_text()).unwrap();
    assert_eq!(body["error"], "response_too_large");
    assert_eq!(body["limit"], 65_536);
    assert!(body["bytes"].as_u64().unwrap() > 140 * 1024, "{body}");
    assert!(body["hint"].as_str().unwrap().contains("page_size"));
    assert!(call.0.get("structuredContent").is_none(), "{}", call.0);
}

#[tokio::test]
async fn an_oversized_write_is_a_success_that_says_not_to_repeat_it() {
    let upstream = memory();
    upstream.respond(
        Method::POST,
        "/api/v3/tag",
        201,
        json!({"id": 4, "label": "x", "echo": "x".repeat(4096)}),
    );
    let mut settings = McpConfig::default();
    settings.max_response_bytes = 1024;
    let mut mcp = Mcp::open(&upstream, settings, Client::Eliciting);
    let call = mcp.call("sonarr_add_tag", json!({"label": "x"})).await;
    call.assert_ok();
    let receipt = call.structured();
    assert_eq!(receipt["id"], 4);
    let omitted = &receipt["response_omitted"];
    assert_eq!(omitted["limit"], 1024);
    assert!(
        omitted["note"].as_str().unwrap().contains("do not repeat"),
        "{omitted}"
    );
    assert!(receipt.get("echo").is_none(), "{receipt}");
    assert_eq!(mcp.sent(), ["POST /api/v3/tag"]);
}

#[tokio::test]
async fn a_release_search_is_refused_unless_it_names_an_episode_or_a_season() {
    let mut mcp = Mcp::over(&memory());
    for arguments in [
        json!({}),
        json!({"series_id": 5}),
        json!({"season_number": 1}),
        json!({"series_id": 5, "episode_id": 9}),
        json!({"series_id": 5, "episode_id": 9, "season_number": 1}),
    ] {
        let call = mcp.call("sonarr_search_releases", arguments).await;
        let text = call.error_text();
        assert!(
            text.contains("an episode id alone, or a series id with a season number"),
            "{text}"
        );
    }
    assert_eq!(mcp.sent(), Vec::<String>::new());
}

#[tokio::test]
async fn an_oversized_error_is_budgeted_too() {
    let upstream = memory();
    upstream.respond(
        Method::POST,
        "/api/v3/tag",
        400,
        json!({"message": "x".repeat(1024)}),
    );
    let mut settings = McpConfig::default();
    settings.max_response_bytes = 512;
    let call = Mcp::open(&upstream, settings, Client::Eliciting)
        .call("sonarr_add_tag", json!({"label": "x"}))
        .await;
    let body: Value = serde_json::from_str(call.error_text()).unwrap();
    assert_eq!(body["error"], "response_too_large");
    assert_eq!(body["limit"], 512);
}

#[tokio::test]
async fn a_failure_carries_sonarrs_message_or_its_whole_answer() {
    for (status, answer, said) in [
        (
            400,
            json!({"errors": [{"errorMessage": "Path is invalid"}]}),
            "status 400: Path is invalid",
        ),
        (
            500,
            json!({"message": "disk full"}),
            "status 500: disk full",
        ),
        (403, json!("blocked"), r#"reverse-proxy rules: "blocked""#),
        (409, json!({"code": 7}), r#"status 409: {"code":7}"#),
    ] {
        let upstream = memory();
        upstream.respond(Method::POST, "/api/v3/tag", status, answer);
        let call = Mcp::over(&upstream)
            .call("sonarr_add_tag", json!({"label": "x"}))
            .await;
        let text = call.error_text();
        assert!(text.contains(said), "{text}");
    }
}

#[tokio::test]
async fn add_series_refuses_a_lookup_without_the_exact_tvdb_id_and_sends_no_post() {
    let upstream = memory();
    upstream.respond(
        Method::GET,
        "/api/v3/series/lookup",
        200,
        json!([{"title": "Other", "tvdbId": 81190}]),
    );
    let mut mcp = Mcp::open(&upstream, McpConfig::default(), Client::Plain);
    let call = mcp
        .call(
            "sonarr_add_series",
            json!({"tvdb_id": 81189, "quality_profile_id": 1, "root_folder": "/tv"}),
        )
        .await;
    assert!(call.error_text().contains("81189"), "{call:?}");
    assert_eq!(mcp.sent(), ["GET /api/v3/series/lookup"]);
    assert_eq!(
        queries(&upstream),
        [vec![("term".to_owned(), "tvdb:81189".to_owned())]]
    );
}

#[tokio::test]
async fn add_series_adds_the_exact_tvdb_match() {
    let upstream = memory();
    upstream.respond(
        Method::GET,
        "/api/v3/series/lookup",
        200,
        json!([
            {"title": "Other", "tvdbId": 81190},
            {"title": "Breaking Bad", "tvdbId": 81189}
        ]),
    );
    upstream.respond(
        Method::POST,
        "/api/v3/series",
        201,
        json!({"id": 5, "title": "Breaking Bad", "tvdbId": 81189}),
    );
    let call = Mcp::open(&upstream, McpConfig::default(), Client::Plain)
        .call(
            "sonarr_add_series",
            json!({"tvdb_id": 81189, "quality_profile_id": 1, "root_folder": "/tv"}),
        )
        .await;
    call.assert_ok();
    let posted = upstream.requests().pop().expect("the add");
    let RecordedBody::Json(body) = posted.body else {
        panic!("the add posts JSON");
    };
    assert_eq!(body["tvdbId"], 81189);
    assert_eq!(body["title"], "Breaking Bad");
}

#[tokio::test]
async fn an_omitted_page_size_sends_25() {
    let upstream = memory();
    upstream.respond(
        Method::GET,
        "/api/v3/queue",
        200,
        json!({"page": 1, "pageSize": 25, "totalRecords": 0, "records": []}),
    );
    let call = Mcp::over(&upstream)
        .call("sonarr_list_queue", json!({}))
        .await;
    assert_eq!(
        call.structured(),
        &json!({"items": [], "count": 0, "page": 1, "page_size": 25, "total_records": 0})
    );
    let query = queries(&upstream).pop().unwrap();
    assert!(
        query.contains(&("pageSize".to_owned(), "25".to_owned())),
        "{query:?}"
    );
    assert!(
        query.contains(&("page".to_owned(), "1".to_owned())),
        "{query:?}"
    );
}

#[tokio::test]
async fn lists_are_compact_unless_verbose() {
    let tags = json!([{"id": 1, "label": "anime", "futureField": "x"}]);
    for (verbose, expected) in [
        (false, json!([{"id": 1, "label": "anime"}])),
        (true, tags.clone()),
    ] {
        let upstream = memory();
        upstream.respond(Method::GET, "/api/v3/tag", 200, &tags);
        let call = Mcp::over(&upstream)
            .call("sonarr_list_tags", json!({"verbose": verbose}))
            .await;
        assert_eq!(call.structured()["items"], expected, "verbose {verbose}");
        assert_eq!(call.structured()["count"], 1);
    }
}

#[tokio::test]
async fn merged_tools_dispatch_on_their_key() {
    for (name, arguments, route) in [
        (
            "sonarr_list_providers",
            json!({"kind": "indexer"}),
            "GET /api/v3/indexer",
        ),
        (
            "sonarr_list_providers",
            json!({"kind": "notification"}),
            "GET /api/v3/notification",
        ),
        (
            "sonarr_get_provider",
            json!({"kind": "download_client", "id": 3}),
            "GET /api/v3/downloadclient/3",
        ),
        (
            "sonarr_get_settings",
            json!({"section": "media_management"}),
            "GET /api/v3/config/mediamanagement",
        ),
        (
            "sonarr_list_log_files",
            json!({"source": "update"}),
            "GET /api/v3/log/file/update",
        ),
    ] {
        let mut mcp = Mcp::over(&memory());
        mcp.call(name, arguments).await;
        assert_eq!(mcp.sent(), [route], "{name}");
    }
}

#[tokio::test]
async fn every_value_reaches_the_client_as_sonarr_sent_it() {
    let url = "https://user:pw@indexer.example/api?t=get&apikey=value-api-key";
    let provider = json!({
        "id": 4, "name": "Newznab", "implementation": "Newznab", "password": "value-extra",
        "fields": [
            {"name": "apiKey", "value": "value-api-key", "privacy": "apiKey"},
            {"name": "username", "value": "value-user", "privacy": "userName"},
            {"name": "baseUrl", "value": url, "privacy": "normal"},
            {"name": "headers", "value": [{"key": "Authorization", "value": "Bearer x"}]}
        ]
    });
    let release = json!({"guid": url, "downloadUrl": url, "indexerId": 1, "title": "Show"});
    let upstream = memory();
    upstream.respond(Method::GET, "/api/v3/{kind}/{id}", 200, &provider);
    upstream.respond(Method::GET, "/api/v3/release", 200, json!([release]));
    let mut mcp = Mcp::over(&upstream);

    let call = mcp
        .call("sonarr_get_provider", json!({"kind": "indexer", "id": 4}))
        .await;
    assert_eq!(call.structured(), &provider);
    let text = call.0["content"][0]["text"].as_str().unwrap();
    assert_eq!(serde_json::from_str::<Value>(text).unwrap(), provider);

    let releases = mcp
        .call(
            "sonarr_search_releases",
            json!({"episode_id": 1, "verbose": true}),
        )
        .await;
    assert_eq!(releases.structured()["items"][0], release);
}
