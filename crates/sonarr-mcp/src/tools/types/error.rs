//! The tool error type.
//!
//! A tool error carries only text safe to show the model: a core error's
//! public message, the validation message of a rejected request, and a hint
//! at the next step. It never carries serde's text, a cause chain or a raw
//! response body.

use rmcp::handler::server::tool::IntoCallToolResult;
use rmcp::model::{CallToolResponse, CallToolResult, ContentBlock};
use serde_json::Value;
use sonarr_core::Error;

/// The most bytes of an upstream validation message a tool error carries.
const UPSTREAM_MESSAGE_LIMIT: usize = 1024;

/// The MCP boundary's error mapping.
#[derive(Debug)]
pub(crate) struct ToolError(String);

impl ToolError {
    /// A failed call: the public message, the upstream validation message of a
    /// rejected request, and a hint at the agent's next step. A `read_only`
    /// tool changed nothing, so its hint never says to check before retrying.
    pub(crate) fn of_call(error: &Error, read_only: bool) -> Self {
        Self(format_tool_error(error, read_only))
    }

    /// The failure as one text-only error result.
    pub(crate) fn into_result(self) -> CallToolResult {
        CallToolResult::error(vec![ContentBlock::text(self.0)])
    }
}

impl From<String> for ToolError {
    fn from(message: String) -> Self {
        Self(message)
    }
}

impl From<serde_json::Error> for ToolError {
    fn from(_error: serde_json::Error) -> Self {
        Self("failed to serialize the tool result".to_owned())
    }
}

impl std::fmt::Display for ToolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl IntoCallToolResult for ToolError {
    fn into_call_tool_result(self) -> Result<CallToolResponse, rmcp::ErrorData> {
        Ok(self.into_result().into())
    }
}

/// Formats a core [`Error`] as a tool-call error string.
fn format_tool_error(error: &Error, read_only: bool) -> String {
    let mut message = error.public_message().into_owned();
    if let Some(upstream) = validation_message(error) {
        message.push_str(": ");
        message.push_str(&upstream);
    }
    if let Some(hint) = hint(error, read_only) {
        message.push_str("; ");
        message.push_str(&hint);
    }
    message
}

/// What the agent should do next after `error`, when there is a clear answer.
fn hint(error: &Error, read_only: bool) -> Option<String> {
    if error.is_not_found() {
        Some("use the matching list tool to find valid ids".to_owned())
    } else if let Error::CommandTimedOut { command_id, .. } = error {
        Some(format!(
            "it may still be running; poll sonarr_get_command with id {command_id}"
        ))
    } else if !read_only && error.outcome_unknown() {
        Some("the request may have reached Sonarr; check before retrying".to_owned())
    } else {
        None
    }
}

/// The validation message Sonarr gave for a request it rejected with 400, 409
/// or 422, capped and
/// redacted: the body's `message`, `detail` or `error`, or the
/// `errorMessage` of each entry of its `errors` list or of the body itself.
fn validation_message(error: &Error) -> Option<String> {
    let Error::Api(api) = error else {
        return None;
    };
    if !matches!(api.status(), 400 | 409 | 422) {
        return None;
    }
    let body: Value = serde_json::from_str(api.message()).ok()?;
    let message = ["message", "detail", "error"]
        .into_iter()
        .find_map(|key| body.get(key).and_then(Value::as_str).map(str::to_owned))
        .or_else(|| {
            let errors = body.get("errors").unwrap_or(&body).as_array()?;
            let messages: Vec<&str> = errors
                .iter()
                .filter_map(|entry| entry.get("errorMessage").and_then(Value::as_str))
                .collect();
            (!messages.is_empty()).then(|| messages.join("; "))
        })?;
    let message = sonarr_core::redact::redact_text(&message);
    Some(truncate(&message, UPSTREAM_MESSAGE_LIMIT).to_owned())
}

/// The longest prefix of `text` that fits `limit` bytes and ends on a
/// character boundary.
fn truncate(text: &str, limit: usize) -> &str {
    let mut end = text.len().min(limit);
    while !text.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    text.get(..end).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{ToolError, truncate};
    use serde_json::json;
    use sonarr_core::Error;
    use sonarr_core::error::TimeoutKind;
    use sonarr_core::testing::api_error;

    const SENTINEL: &str = "SENTINEL";

    /// The error of a tool that writes.
    fn text(error: &Error) -> String {
        ToolError::of_call(error, false).to_string()
    }

    /// The error of a tool that only reads.
    fn read_text(error: &Error) -> String {
        ToolError::of_call(error, true).to_string()
    }

    #[test]
    fn a_decoder_failure_is_the_public_message_only() {
        let source = serde_json::from_str::<String>(&format!("{SENTINEL}null")).unwrap_err();
        let msg = read_text(&Error::Deserialization {
            endpoint: "GET /api/v3/tag",
            source: source.into(),
        });
        assert_eq!(
            msg,
            "Sonarr returned an unexpected response from GET /api/v3/tag"
        );
    }

    #[test]
    fn not_found_gets_a_hint() {
        assert_eq!(
            text(&Error::NotFound {
                kind: "Tag",
                id: "5".into(),
            }),
            "Tag 5 not found.; use the matching list tool to find valid ids"
        );
        assert_eq!(
            text(&api_error(404, "private upstream text")),
            "Sonarr API request failed with status 404; use the matching list tool to find valid ids"
        );
    }

    #[test]
    fn a_server_failure_keeps_its_body_out() {
        assert_eq!(
            text(&api_error(500, json!({"message": SENTINEL}).to_string())),
            "Sonarr API request failed with status 500; \
             the request may have reached Sonarr; check before retrying"
        );
        assert_eq!(
            text(&api_error(400, SENTINEL)),
            "Sonarr API request failed with status 400"
        );
    }

    #[test]
    fn a_rejected_request_carries_its_validation_message() {
        for (body, expected) in [
            (json!({"message": "name is required"}), "name is required"),
            (json!({"detail": "bad detail"}), "bad detail"),
            (json!({"error": "bad request"}), "bad request"),
            (
                json!({"errors": [{"errorMessage": "Path is invalid"}, {"errorMessage": "Too short"}]}),
                "Path is invalid; Too short",
            ),
            (
                json!([{"propertyName": "Path", "errorMessage": "Path is invalid", "attemptedValue": SENTINEL}]),
                "Path is invalid",
            ),
        ] {
            assert_eq!(
                text(&api_error(400, body.to_string())),
                format!("Sonarr API request failed with status 400: {expected}")
            );
        }
        assert_eq!(
            text(&api_error(409, json!({"errors": []}).to_string())),
            "Sonarr API request failed with status 409"
        );
    }

    #[test]
    fn a_validation_message_is_redacted_and_capped_at_1_kib() {
        let msg = text(&api_error(
            422,
            json!({"message": "fetch http://x/api?apikey=hunter2"}).to_string(),
        ));
        assert!(!msg.contains("hunter2"), "{msg}");
        assert!(msg.contains("apikey=********"), "{msg}");

        let long = text(&api_error(
            400,
            json!({"message": "é".repeat(600)}).to_string(),
        ));
        let upstream = long
            .strip_prefix("Sonarr API request failed with status 400: ")
            .unwrap();
        assert_eq!(upstream, "é".repeat(512));
        assert_eq!(truncate("éé", 3), "é");
    }

    #[test]
    fn an_unknown_outcome_tells_the_agent_to_check_before_retrying() {
        assert_eq!(
            text(&Error::Timeout {
                kind: TimeoutKind::Request,
            }),
            "Sonarr did not answer within the request timeout; \
             the request may have reached Sonarr; check before retrying"
        );
        assert_eq!(
            text(&Error::Timeout {
                kind: TimeoutKind::Connect,
            }),
            "timed out connecting to Sonarr"
        );
    }

    #[test]
    fn a_read_never_says_to_check_before_retrying() {
        assert_eq!(
            read_text(&api_error(500, "")),
            "Sonarr API request failed with status 500"
        );
        assert_eq!(
            read_text(&Error::Timeout {
                kind: TimeoutKind::Request,
            }),
            "Sonarr did not answer within the request timeout"
        );
    }

    #[test]
    fn a_command_still_running_is_polled_by_id() {
        let msg = text(&Error::CommandTimedOut {
            command_id: sonarr_core::models::CommandId::try_from(42).unwrap(),
            timeout: std::time::Duration::from_secs(30),
        });
        assert_eq!(
            msg,
            "command 42 did not finish within 30s; \
             it may still be running; poll sonarr_get_command with id 42"
        );
    }

    #[test]
    fn a_partial_bulk_delete_names_the_deleted_ids_and_the_public_cause() {
        let msg = text(&Error::PartialBulkDelete {
            deleted_ids: vec![101, 102],
            source: Box::new(api_error(500, SENTINEL)),
        });
        assert_eq!(
            msg,
            "bulk delete failed after deleting ids [101, 102]: \
             Sonarr API request failed with status 500; \
             the request may have reached Sonarr; check before retrying"
        );
        assert_eq!(
            text(&Error::Authentication),
            Error::Authentication.to_string()
        );
    }

    #[test]
    fn a_serialization_failure_is_a_fixed_text() {
        let source = serde_json::from_str::<u8>(SENTINEL).unwrap_err();
        assert_eq!(
            ToolError::from(source).to_string(),
            "failed to serialize the tool result"
        );
    }
}
