//! Integration tests for [`Commands::wait`] reading commands from the
//! in-memory transport. Each wait is answered with a finished command at
//! once, so no test sleeps.
//!
//! [`Commands::wait`]: sonarr_core::client::Commands::wait

use std::time::Duration;

use sonarr_core::client::CommandWaitOptions;
use sonarr_core::models::{CommandId, CommandResource};
use sonarr_core::testing::RecordedBody;
use sonarr_core::{Error, Method, SecretString, SonarrClient};

use crate::common::{memory, only_request};

const KEY: &str = "0123456789abcdef0123456789abcdef";

#[expect(clippy::unwrap_used, reason = "the command id literal is positive")]
fn command_id() -> CommandId {
    CommandId::try_from(7).unwrap()
}

/// Waits on command 7, answered with `status` and `body`, and checks the
/// wait read the command exactly once.
#[expect(
    clippy::unwrap_used,
    reason = "an in-memory client builds and the poll options are in range"
)]
async fn wait_against(
    status: u16,
    body: serde_json::Value,
) -> sonarr_core::Result<CommandResource> {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/command/{id}", status, body);
    let client = SonarrClient::builder()
        .in_memory(memory.clone())
        .api_key(SecretString::from(KEY))
        .build()
        .unwrap();
    let options = CommandWaitOptions::new(Duration::from_secs(30), Duration::from_secs(1)).unwrap();
    let result = client.commands().wait(command_id(), options).await;
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str(), request.body),
        (Method::GET, "/api/v3/command/7", RecordedBody::None)
    );
    assert!(request.query.is_empty(), "{:?}", request.query);
    result
}

#[tokio::test]
async fn a_completed_command_is_returned() {
    let command = wait_against(
        200,
        serde_json::json!({"id": 7, "name": "RssSync", "status": "completed"}),
    )
    .await
    .unwrap();
    assert_eq!(command.id, Some(command_id()));
    assert_eq!(command.name.as_deref(), Some("RssSync"));
}

#[tokio::test]
async fn a_failed_command_is_command_failed_with_its_message_as_sent() {
    let error = wait_against(
        200,
        serde_json::json!({"id": 7, "status": "failed", "message": "bad apikey=a1b2"}),
    )
    .await
    .unwrap_err();
    assert!(
        matches!(&error, Error::CommandFailed { command_id: id, message }
            if *id == command_id() && message == "bad apikey=a1b2"),
        "{error:?}"
    );
    assert_eq!(error.public_message(), "command 7 failed");
}

#[tokio::test]
async fn an_aborted_command_is_command_aborted() {
    let error = wait_against(200, serde_json::json!({"id": 7, "status": "aborted"}))
        .await
        .unwrap_err();
    assert!(
        matches!(&error, Error::CommandAborted { command_id: id, status }
            if *id == command_id() && status == "aborted"),
        "{error:?}"
    );
}

#[tokio::test]
async fn an_unknown_command_is_not_found() {
    let error = wait_against(404, serde_json::json!({})).await.unwrap_err();
    assert!(
        matches!(&error, Error::NotFound { kind: "Command", id, .. } if id == "7"),
        "{error:?}"
    );
}

#[test]
fn wait_options_refuse_a_poll_below_100_ms_or_above_the_timeout() {
    for (timeout, poll) in [
        (Duration::from_secs(1), Duration::from_millis(99)),
        (Duration::from_secs(1), Duration::ZERO),
        (Duration::from_secs(1), Duration::from_millis(1001)),
    ] {
        let error = CommandWaitOptions::new(timeout, poll).unwrap_err();
        assert!(
            matches!(&error, Error::InvalidInput { field, .. } if field == "poll_interval"),
            "{timeout:?}/{poll:?}: {error:?}"
        );
    }
    let edge = CommandWaitOptions::new(Duration::from_secs(1), Duration::from_millis(100)).unwrap();
    assert_eq!(edge.poll_interval(), Duration::from_millis(100));
    let equal = CommandWaitOptions::new(Duration::from_secs(1), Duration::from_secs(1)).unwrap();
    assert_eq!(equal.timeout(), Duration::from_secs(1));
}

#[test]
fn default_wait_options_poll_every_two_seconds_for_five_minutes() {
    let options = CommandWaitOptions::default();
    assert_eq!(options.timeout(), Duration::from_secs(300));
    assert_eq!(options.poll_interval(), Duration::from_secs(2));
}
