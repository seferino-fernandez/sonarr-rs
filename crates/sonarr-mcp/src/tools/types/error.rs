//! The tool error type.
//!
//! A tool error carries a core error's user message, which says what failed and
//! what Sonarr answered, and a hint at the next step. It never carries serde's
//! text or a cause chain.

use rmcp::handler::server::tool::IntoCallToolResult;
use rmcp::model::{CallToolResponse, CallToolResult, ContentBlock};
use sonarr_core::Error;

/// The MCP boundary's error mapping.
#[derive(Debug)]
pub(crate) struct ToolError(String);

impl ToolError {
    /// A failed call: what failed, what Sonarr said about it, and a hint at the
    /// agent's next step. A `read_only` tool changed nothing, so its hint never
    /// says to check before retrying.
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
    let mut message = error.user_message();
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

#[cfg(test)]
mod tests {
    use super::ToolError;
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
                response: None,
            }),
            "Tag 5 not found.; use the matching list tool to find valid ids"
        );
        assert_eq!(
            text(&api_error(404, r#"{"message": "NotFound"}"#)),
            "Sonarr API request failed with status 404: NotFound; use the matching list tool to find valid ids"
        );
    }

    #[test]
    fn a_failure_carries_what_sonarr_said() {
        assert_eq!(
            text(&api_error(500, r#"{"message": "disk full"}"#)),
            "Sonarr API request failed with status 500: disk full; \
             the request may have reached Sonarr; check before retrying"
        );
        assert_eq!(
            text(&api_error(400, "not JSON")),
            "Sonarr API request failed with status 400: not JSON"
        );
        assert_eq!(
            text(&Error::CommandFailed {
                command_id: sonarr_core::models::CommandId::try_from(5).unwrap(),
                message: "indexer down".to_owned(),
            }),
            "command 5 failed: indexer down"
        );
    }

    #[test]
    fn what_sonarr_said_is_shown_as_sent() {
        let said = format!("fetch http://x/api?apikey=hunter2 {}", "é".repeat(2000));
        assert_eq!(
            text(&api_error(422, json!({"message": said}).to_string())),
            format!("Sonarr API request failed with status 422: {said}")
        );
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
    fn a_partial_bulk_delete_names_the_deleted_ids_and_the_cause() {
        let msg = text(&Error::PartialBulkDelete {
            deleted_ids: vec![101, 102],
            source: Box::new(api_error(500, "disk full")),
        });
        assert_eq!(
            msg,
            "bulk delete failed after deleting ids [101, 102]: \
             Sonarr API request failed with status 500: disk full; \
             the request may have reached Sonarr; check before retrying"
        );
        assert_eq!(
            text(&Error::MissingApiKey),
            Error::MissingApiKey.to_string()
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
