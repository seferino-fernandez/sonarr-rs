//! The redacted success output every tool handler returns.

use rmcp::handler::server::tool::IntoCallToolResult;
use rmcp::model::{CallToolResponse, CallToolResult, ContentBlock};
use serde::Serialize;
use serde_json::{Map, Value};
use sonarr_core::redact::{Redacted, Secrets};

use super::ToolError;

/// A successful handler output: core's [`Redacted`] value. The call pipeline
/// budgets the whole result once it is built.
pub(crate) struct ToolOutput<T> {
    redacted: Result<Redacted<T>, serde_json::Error>,
}

impl<T> std::fmt::Debug for ToolOutput<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolOutput").finish_non_exhaustive()
    }
}

impl<T: Serialize> ToolOutput<T> {
    pub(crate) fn new(data: &T, secrets: &Secrets) -> Self {
        Self {
            redacted: Redacted::new(data, secrets),
        }
    }
}

impl<T> ToolOutput<T> {
    pub(in crate::tools) fn into_result(self) -> Result<CallToolResult, ToolError> {
        let (value, text) = self.redacted?.into_parts();
        // Structured content must be an object, so a list is wrapped; its
        // text is built around the already serialized items.
        let (value, text) = match value {
            Value::Array(items) => {
                let count = items.len();
                let text = format!("{{\"count\":{count},\"items\":{text}}}");
                let mut object = Map::new();
                object.insert("count".to_owned(), Value::from(count));
                object.insert("items".to_owned(), Value::Array(items));
                (Value::Object(object), text)
            }
            other @ (Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Object(_)) => (other, text),
        };
        // The output, its secrets already masked, moves into the structured
        // content and its one serialization becomes the text.
        let mut result = CallToolResult::success(vec![ContentBlock::text(text)]);
        result.structured_content = Some(value);
        Ok(result)
    }
}

impl<T> IntoCallToolResult for ToolOutput<T> {
    fn into_call_tool_result(self) -> Result<CallToolResponse, rmcp::ErrorData> {
        match self.into_result() {
            Ok(result) => Ok(result.into()),
            Err(error) => error.into_call_tool_result(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ToolOutput;
    use serde_json::{Value, json};
    use sonarr_core::SecretString;
    use sonarr_core::redact::Secrets;

    fn output<T: serde::Serialize>(data: &T) -> ToolOutput<T> {
        ToolOutput::new(data, &Secrets::default())
    }

    fn json_result<T: serde::Serialize>(data: &T) -> rmcp::model::CallToolResult {
        output(data).into_result().unwrap()
    }

    #[test]
    fn result_payload_is_serialized_once() {
        use serde::{Serialize, Serializer};
        struct Once(std::cell::Cell<usize>);
        impl Serialize for Once {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                self.0.set(self.0.get() + 1);
                serializer.serialize_str("https://indexer.example/api?limit=20")
            }
        }
        let payload = Once(std::cell::Cell::new(0));
        let result = output(&payload).into_result().unwrap();
        assert_eq!(payload.0.get(), 1);
        assert_eq!(
            result.structured_content,
            Some(json!("https://indexer.example/api?limit=20"))
        );
    }

    #[test]
    fn text_is_the_one_serialization_of_the_structured_content() {
        for payload in [
            json!([]),
            json!([{"id": 1}, {"token": 5}]),
            json!({"url": "https://x/?token=secret", "name": "café \"TV\"\n\\"}),
            json!({"number": 1.2, "nested": [false, null, 42]}),
            json!({"controls": "\u{1}\u{1f}", "nested": ["before\u{1}after\u{1f}"]}),
        ] {
            let full = json_result(&payload);
            let text = full.content[0].as_text().unwrap().text.clone();
            let structured = full.structured_content.clone().unwrap();
            assert_eq!(text, serde_json::to_string(&structured).unwrap());
            assert_eq!(full.content.len(), 1);
            assert_eq!(full.is_error, Some(false));
        }
    }

    /// The address of the heap buffer of the string under `key`.
    fn buffer(value: &Value, key: &str) -> *const u8 {
        value[key].as_str().expect("string member").as_ptr()
    }

    #[test]
    fn the_redacted_value_moves_into_the_structured_content() {
        let redacted = sonarr_core::redact::Redacted::new(
            &json!({"blob": "x".repeat(4096), "apiKey": "fixture-secret"}),
            &Secrets::default(),
        )
        .unwrap();
        let before = buffer(redacted.as_redacted_ref(), "blob");
        let result = ToolOutput {
            redacted: Ok(redacted),
        }
        .into_result()
        .unwrap();
        let structured = result.structured_content.as_ref().unwrap();
        assert_eq!(buffer(structured, "blob"), before);
        assert_eq!(structured["apiKey"], "********");
    }

    #[test]
    fn serialization_failure_remains_a_tool_error() {
        use rmcp::handler::server::tool::IntoCallToolResult;
        struct Invalid;
        impl serde::Serialize for Invalid {
            fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom("invalid upstream value"))
            }
        }
        let rmcp::model::CallToolResponse::Complete(result) =
            output(&Invalid).into_call_tool_result().unwrap()
        else {
            panic!("must complete")
        };
        assert_eq!(result.is_error, Some(true));
        assert_eq!(
            result.content[0].as_text().unwrap().text,
            "failed to serialize the tool result"
        );
    }

    #[test]
    fn wraps_top_level_array_as_object() {
        let value = json_result(&json!([{ "id": 1 }, { "id": 2 }]))
            .structured_content
            .unwrap();
        assert_eq!(value["count"], json!(2));
        assert_eq!(value["items"], json!([{ "id": 1 }, { "id": 2 }]));
    }

    #[test]
    fn passes_object_through_unchanged() {
        let data = json!({ "page": 1, "records": [] });
        assert_eq!(json_result(&data).structured_content, Some(data));
    }

    #[test]
    fn masks_secret_keys_carried_in_model_extra_and_the_configured_key() {
        let tag: sonarr_core::models::TagResource = serde_json::from_value(json!({
            "id": 3,
            "label": "key 0123456789abcdef0123456789abcdef",
            "password": "hunter2",
            "futureColor": "teal",
        }))
        .unwrap();
        let secrets = Secrets::new(SecretString::from("0123456789abcdef0123456789abcdef"));
        let result = ToolOutput::new(&tag, &secrets).into_result().unwrap();
        let value = result.structured_content.unwrap();
        assert_eq!(value["password"], json!("********"));
        assert_eq!(value["label"], json!("key ********"));
        assert_eq!(value["futureColor"], json!("teal"));
        assert_eq!(value["id"], json!(3));
        assert!(
            !result.content[0]
                .as_text()
                .unwrap()
                .text
                .contains("hunter2")
        );
    }
}
