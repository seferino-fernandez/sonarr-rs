//! Arguments are checked before anything with an effect: an undeclared or
//! malformed argument is a tool error and Sonarr sees no request.

use serde_json::{Value, json};
use sonarr_mcp::ConfirmDestructive;

use crate::common::memory;
use crate::common::{Call, Client, Mcp, SENTINEL, accept, confirming};

/// Asserts `call` is the refusal of the undeclared argument `key`.
fn assert_unknown_key(call: &Call, key: &str) {
    let text = call.error_text();
    assert!(
        text.starts_with(&format!("invalid_arguments: unknown argument \"{key}\"; ")),
        "{text}"
    );
}

/// Calls `name` with `arguments` and asserts the undeclared `key` is
/// refused before any request.
async fn reject_with_zero_requests(name: &str, arguments: Value, key: &str) {
    let mut mcp = Mcp::over(&memory());
    let call = mcp.call(name, arguments).await;
    assert_unknown_key(&call, key);
    assert_eq!(mcp.sent(), Vec::<String>::new());
}

#[tokio::test]
async fn every_tool_refuses_an_unknown_argument_by_name_before_any_request() {
    for policy in [
        ConfirmDestructive::Auto,
        ConfirmDestructive::Require,
        ConfirmDestructive::Off,
    ] {
        for client in Client::ALL {
            let mut mcp = Mcp::open(&memory(), confirming(policy), client);
            for name in mcp.tool_names().await {
                // Tools with required parameters still name the unknown key first.
                let call = mcp.call(&name, json!({"__unknown": 1})).await;
                assert_unknown_key(&call, "__unknown");
            }
            assert_eq!(mcp.sent(), Vec::<String>::new(), "{policy:?} {client:?}");
        }
    }
}

#[tokio::test]
async fn a_confirmation_retry_does_not_skip_the_key_check() {
    let mut mcp = Mcp::over(&memory());
    let call = mcp
        .answer(
            "sonarr_delete_series",
            json!({"id": 1, "unexpected": true}),
            "invalid-state",
            accept(),
        )
        .await;
    assert_unknown_key(&call, "unexpected");
    assert_eq!(mcp.sent(), Vec::<String>::new());
}

#[tokio::test]
async fn unknown_parameters_are_rejected() {
    reject_with_zero_requests(
        "sonarr_run_command",
        json!({"name": "Backup", "path": "/downloads/x"}),
        "path",
    )
    .await;
}

#[tokio::test]
async fn episode_file_params_reject_unknown_keys() {
    reject_with_zero_requests(
        "sonarr_bulk_delete_episode_files",
        json!({"ids": [1], "delete_files": true}),
        "delete_files",
    )
    .await;
}

#[tokio::test]
async fn queue_list_rejects_camel_case_series_ids() {
    reject_with_zero_requests("sonarr_list_queue", json!({"seriesIds": [1]}), "seriesIds").await;
}

#[tokio::test]
async fn exclusion_write_params_reject_config_key() {
    for name in ["sonarr_create_exclusion", "sonarr_update_exclusion"] {
        reject_with_zero_requests(name, json!({"config": {"tvdbId": 1}}), "config").await;
    }
}

#[tokio::test]
async fn non_destructive_unknown_key_sends_zero_requests() {
    reject_with_zero_requests(
        "sonarr_list_series",
        json!({"tvdb_id": 1, "unexpected": true}),
        "unexpected",
    )
    .await;
}

#[tokio::test]
async fn add_series_refuses_a_lookup_term() {
    reject_with_zero_requests(
        "sonarr_add_series",
        json!({"term": "Show", "quality_profile_id": 1, "root_folder": "/tv"}),
        "term",
    )
    .await;
}

#[tokio::test]
async fn no_params_unknown_key_sends_zero_requests() {
    let mut mcp = Mcp::over(&memory());
    let call = mcp
        .call("sonarr_get_system_status", json!({"unexpected": true}))
        .await;
    assert_eq!(
        call.error_text(),
        "invalid_arguments: unknown argument \"unexpected\"; this tool takes no arguments"
    );
    assert_eq!(mcp.sent(), Vec::<String>::new());
}

#[tokio::test]
async fn nested_unknown_keys_are_refused_before_any_request() {
    for (arguments, refusal) in [
        (
            json!({"series": [{"id": 1, "unexpected": true}]}),
            "invalid_arguments: series[0].unexpected: unknown key",
        ),
        (
            json!({"series": [{"id": 1, "seasons": [
                {"season_number": 0, "monitored": true, "unexpected": true}
            ]}]}),
            "invalid_arguments: series[0].seasons[0].unexpected: unknown key",
        ),
    ] {
        let mut mcp = Mcp::over(&memory());
        let call = mcp.call("sonarr_set_season_monitoring", arguments).await;
        assert_eq!(call.error_text(), refusal);
        assert_eq!(mcp.sent(), Vec::<String>::new());
    }
}

#[tokio::test]
async fn a_wrong_typed_argument_on_a_destructive_tool_is_refused_without_a_prompt() {
    let mut mcp = Mcp::over(&memory());
    let call = mcp
        .call("sonarr_delete_series", json!({"id": SENTINEL}))
        .await;
    let text = call.error_text();
    assert_eq!(text, "invalid_arguments: id: must be an integer");
    assert!(!text.contains(SENTINEL), "{text}");
    assert_eq!(mcp.sent(), Vec::<String>::new());
}

#[tokio::test]
async fn a_decode_failure_carries_no_serde_text() {
    let mut mcp = Mcp::over(&memory());
    for (name, arguments) in [
        ("sonarr_get_tag", json!({"id": SENTINEL})),
        ("sonarr_list_series", json!({"page": [SENTINEL]})),
        ("sonarr_add_tag", json!({})),
    ] {
        let call = mcp.call(name, arguments).await;
        let text = call.error_text();
        assert!(text.starts_with("invalid_arguments: "), "{text}");
        for serde_text in [
            SENTINEL,
            " at line ",
            "invalid type",
            "missing field",
            "expected",
            "`",
            "string \"",
        ] {
            assert!(!text.contains(serde_text), "{text}");
        }
    }
    assert_eq!(mcp.sent(), Vec::<String>::new());
}

#[tokio::test]
async fn a_non_positive_id_is_refused_alike_by_every_tool() {
    for (name, arguments, refusal) in [
        ("sonarr_get_tag", json!({"id": 0}), "id"),
        (
            "sonarr_get_provider",
            json!({"kind": "indexer", "id": 0}),
            "id",
        ),
        (
            "sonarr_delete_provider",
            json!({"kind": "metadata", "id": -3}),
            "id",
        ),
        (
            "sonarr_bulk_delete_episode_files",
            json!({"ids": [2, 0]}),
            "ids[1]",
        ),
        (
            "sonarr_bulk_delete_providers",
            json!({"kind": "indexer", "ids": [2, 0]}),
            "ids[1]",
        ),
    ] {
        let mut mcp = Mcp::over(&memory());
        let call = mcp.call(name, arguments).await;
        assert_eq!(
            call.error_text(),
            format!("invalid_arguments: {refusal}: must be a positive integer"),
            "{name}"
        );
        assert_eq!(mcp.sent(), Vec::<String>::new());
    }
}

#[tokio::test]
async fn out_of_range_paging_is_refused_before_any_request() {
    for arguments in [json!({"page_size": 101}), json!({"page": 0})] {
        let mut mcp = Mcp::open(
            &memory(),
            confirming(ConfirmDestructive::Auto),
            Client::Plain,
        );
        let call = mcp.call("sonarr_list_queue", arguments).await;
        let text = call.error_text();
        assert!(text.starts_with("invalid_arguments: page"), "{text}");
        assert_eq!(mcp.sent(), Vec::<String>::new());
    }
}

#[tokio::test]
async fn bulk_provider_tools_refuse_kinds_and_settings_they_lack() {
    for (arguments, refusal) in [
        (
            json!({"kind": "notification", "ids": [1]}),
            "invalid_arguments: kind: must be one of indexer, download_client, import_list",
        ),
        (
            json!({"kind": "indexer", "ids": [1], "enable": true}),
            "invalid_arguments: enable does not apply to indexers",
        ),
        (
            json!({"kind": "import_list", "ids": [0], "enable_automatic_add": true}),
            "invalid_arguments: ids[0]: must be a positive integer",
        ),
    ] {
        let mut mcp = Mcp::over(&memory());
        let call = mcp.call("sonarr_bulk_edit_providers", arguments).await;
        let text = call.error_text();
        assert!(text.starts_with(refusal), "{text}");
        assert_eq!(mcp.sent(), Vec::<String>::new());
    }
}
