//! Read-only mode lists and runs only the tools that read, and refuses the
//! others before any check that could prompt or reach Sonarr.

#![expect(
    clippy::indexing_slicing,
    reason = "indexing a serde_json::Value by key or position yields Null when absent and never panics"
)]

use serde_json::{Value, json};
use sonarr_core::Method;
use sonarr_mcp::McpConfig;

use crate::common::memory;
use crate::common::{Call, Client, Mcp, read_only};

/// Asserts `call` is the read-only refusal.
fn assert_read_only_refusal(call: &Call) {
    let text = call.error_text();
    assert!(text.starts_with("read_only:"), "{text}");
    assert!(text.contains("the server runs in read-only mode"), "{text}");
    assert!(text.contains("modifies sonarr"), "{text}");
}

/// Whether `tool`, as `tools/list` describes it, is annotated read-only.
fn reads(tool: &Value) -> bool {
    tool["annotations"]["readOnlyHint"] == true
}

/// Whether `tool` is annotated destructive.
fn destroys(tool: &Value) -> bool {
    tool["annotations"]["destructiveHint"] == true
}

#[tokio::test]
async fn read_write_and_destructive_tools_each_meet_the_mode() {
    // A read, a write and a destructive tool, with arguments that would
    // otherwise send a request.
    for (name, arguments, kind) in [
        ("sonarr_list_tags", json!({}), "read"),
        (
            "sonarr_add_tag",
            json!({"label": "read-only-test"}),
            "write",
        ),
        ("sonarr_delete_series", json!({"id": 1}), "destructive"),
    ] {
        for client in Client::ALL {
            let upstream = memory();
            upstream.respond(Method::GET, "/api/v3/tag", 200, json!([]));
            let mut mcp = Mcp::open(&upstream, read_only(), client);
            let listed = mcp.tool_names().await.contains(&name.to_owned());
            let call = mcp.call(name, arguments.clone()).await;
            if kind == "read" {
                assert!(listed, "{name}");
                call.assert_ok();
                assert_eq!(mcp.sent(), ["GET /api/v3/tag"], "{name}");
            } else {
                assert!(!listed, "{name} is hidden");
                assert_read_only_refusal(&call);
                assert_eq!(mcp.sent(), Vec::<String>::new(), "{name}");
            }
        }
    }
}

#[tokio::test]
async fn read_only_lists_exactly_the_read_tools_and_off_lists_everything() {
    let all = Mcp::over(&memory()).tools().await;
    let reading: Vec<Value> = all.iter().filter(|tool| reads(tool)).cloned().collect();
    let listed = Mcp::open(&memory(), read_only(), Client::Eliciting)
        .tools()
        .await;
    assert_eq!(listed, reading);
    assert!(listed.len() < all.len());
    assert!(all.iter().any(destroys));
    assert!(!listed.iter().any(destroys));
}

#[tokio::test]
async fn read_only_refuses_every_hidden_tool_before_validation_or_confirmation() {
    let all = Mcp::over(&memory()).tools().await;
    let upstream = memory();
    let mut mcp = Mcp::open(&upstream, read_only(), Client::Eliciting);
    // Invalid arguments on every hidden tool must still yield the mode error.
    for tool in all.iter().filter(|tool| !reads(tool)) {
        let name = tool["name"].as_str().unwrap_or_default();
        let call = mcp.call(name, json!({"unexpected": true})).await;
        assert_read_only_refusal(&call);
    }
    assert_eq!(mcp.sent(), Vec::<String>::new());
}

#[tokio::test]
async fn read_only_read_calls_match_off() {
    let upstream = memory();
    upstream.respond(Method::GET, "/api/v3/series", 200, json!([]));
    let off = Mcp::open(&upstream, McpConfig::default(), Client::Eliciting)
        .call("sonarr_list_series", json!({}))
        .await;
    let on = Mcp::open(&upstream, read_only(), Client::Eliciting)
        .call("sonarr_list_series", json!({}))
        .await;
    assert_eq!(off.0, on.0);
    on.assert_ok();
    assert_eq!(upstream.requests().len(), 2);
}

#[tokio::test]
async fn an_unknown_tool_is_a_protocol_error_in_every_mode() {
    for settings in [McpConfig::default(), read_only()] {
        let mut mcp = Mcp::open(&memory(), settings, Client::Eliciting);
        let response = mcp
            .request(
                "tools/call",
                json!({"name": "unknown_tool", "arguments": {}}),
            )
            .await;
        assert_eq!(response["error"]["message"], "tool not found", "{response}");
    }
}
