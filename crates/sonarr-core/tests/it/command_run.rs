//! Integration tests for queuing commands with
//! [`Commands::run`](sonarr_core::client::Commands::run).

use serde_json::json;
use sonarr_core::requests::CommandRequest;
use sonarr_core::testing::{Canned, InMemory, RecordedBody};
use sonarr_core::{Error, Method};

use crate::common::{client_for, fixture, id, memory, only_request};

/// The `CommandResource` Sonarr returns with its 201 for a queued command.
#[expect(
    clippy::indexing_slicing,
    reason = "the fixture is a JSON object, so indexing it inserts rather than panics"
)]
fn queued_command(id: i32, name: &str) -> serde_json::Value {
    let mut command = fixture("v3", "command_queued");
    command["id"] = json!(id);
    for key in ["name", "commandName"] {
        command[key] = json!(name);
    }
    command["body"]["name"] = json!(name);
    command
}

/// An `InMemory` answering `POST /api/v3/command` with `canned`.
fn command_endpoint(canned: Canned) -> InMemory {
    let memory = memory();
    memory.respond_with(Method::POST, "/api/v3/command", canned);
    memory
}

/// Checks the one request `memory` saw was a command post with `body`.
fn assert_posted(memory: &InMemory, body: serde_json::Value) {
    let request = only_request(memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::POST, "/api/v3/command")
    );
    assert!(request.query.is_empty(), "{:?}", request.query);
    assert_eq!(request.body, RecordedBody::Json(body));
}

/// `value` as a JSON object.
#[expect(clippy::panic, reason = "every caller passes an object literal")]
fn object(value: serde_json::Value) -> serde_json::Map<String, serde_json::Value> {
    let serde_json::Value::Object(map) = value else {
        panic!("expected a JSON object, got {value}");
    };
    map
}

#[tokio::test]
async fn without_a_body_sends_only_the_name() {
    let memory = command_endpoint(Canned::json(201, &queued_command(41, "Backup")));

    let command = client_for(&memory)
        .commands()
        .run(CommandRequest::new("Backup", None).unwrap())
        .await
        .unwrap();

    assert_posted(&memory, json!({"name": "Backup"}));
    assert_eq!(command.id, Some(id(41)));
    assert_eq!(command.name, Some("Backup".to_owned()));
    assert_eq!(
        command.trigger,
        Some(sonarr_core::models::CommandTrigger::Manual)
    );
}

#[tokio::test]
async fn body_keys_are_sent_at_the_top_level_next_to_the_name() {
    let memory = command_endpoint(Canned::json(
        201,
        &queued_command(42, "DownloadedEpisodesScan"),
    ));

    let command = client_for(&memory)
        .commands()
        .run(
            CommandRequest::new(
                "DownloadedEpisodesScan",
                Some(object(json!({
                    "path": "/downloads/complete/Show.S01E01",
                    "importMode": "copy"
                }))),
            )
            .unwrap(),
        )
        .await
        .unwrap();

    assert_posted(
        &memory,
        json!({
            "name": "DownloadedEpisodesScan",
            "path": "/downloads/complete/Show.S01E01",
            "importMode": "copy"
        }),
    );
    assert_eq!(command.id, Some(id(42)));
}

#[tokio::test]
async fn a_body_name_matching_the_command_name_is_accepted() {
    let memory = command_endpoint(Canned::json(201, &queued_command(43, "ImportListSync")));

    client_for(&memory)
        .commands()
        .run(
            CommandRequest::new(
                "ImportListSync",
                Some(object(json!({"name": "ImportListSync", "definitionId": 3}))),
            )
            .unwrap(),
        )
        .await
        .unwrap();

    assert_posted(
        &memory,
        json!({"name": "ImportListSync", "definitionId": 3}),
    );
}

#[test]
fn a_conflicting_body_name_fails_before_any_request() {
    let error =
        CommandRequest::new("Backup", Some(object(json!({"name": "DeleteLogFiles"})))).unwrap_err();

    let Error::InvalidInput { message, .. } = error else {
        panic!("expected Error::InvalidInput, got {error:?}");
    };
    assert!(message.contains("DeleteLogFiles"), "{message}");
    assert!(message.contains("Backup"), "{message}");
}

#[tokio::test]
async fn a_sonarr_error_surfaces_with_its_status_and_raw_body() {
    let raw = r#"{"message":"Unknown command NotACommand"}"#;
    let memory = command_endpoint(Canned::text(500, raw));

    let error = client_for(&memory)
        .commands()
        .run(CommandRequest::new("NotACommand", None).unwrap())
        .await
        .unwrap_err();

    assert_posted(&memory, json!({"name": "NotACommand"}));
    let Error::Api(api) = error else {
        panic!("expected Error::Api, got {error:?}");
    };
    assert_eq!((api.status(), api.message()), (500, raw));
}
