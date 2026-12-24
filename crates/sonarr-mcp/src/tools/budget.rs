//! Bounds the serialized size of a whole tool result.

use rmcp::model::{CallToolResult, ContentBlock};
use serde_json::{Map, Value};

use super::types::ToolOutput;

/// What the agent should do with a result that is too large.
const HINT: &str = "narrow the call: pass a smaller page_size, a filter, or use a get tool";

/// The text of a too-large result when the limit cannot hold even the
/// `response_too_large` diagnostic.
const TOO_LARGE: &str = "response_too_large";

/// A writer that only counts the bytes written to it, so measuring a value
/// never allocates its serialization.
#[derive(Debug, Default)]
pub(super) struct ByteCount(usize);

impl ByteCount {
    /// The bytes counted so far.
    pub(super) const fn bytes(&self) -> usize {
        self.0
    }
}

impl std::io::Write for ByteCount {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0 = self.0.saturating_add(buf.len());
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The exact compact JSON size of `value`, written into `count`; `None` when
/// it does not serialize.
fn serialized_len_into<W: std::io::Write>(
    value: &impl serde::Serialize,
    mut count: W,
) -> Option<W> {
    serde_json::to_writer(&mut count, value).ok()?;
    Some(count)
}

/// The exact compact JSON size of `value`, measured by streaming it into a
/// [`ByteCount`]; `None` when it does not serialize.
pub(super) fn serialized_len(value: &impl serde::Serialize) -> Option<usize> {
    serialized_len_into(value, ByteCount::default()).map(|count| count.bytes())
}

/// Replaces a read-only tool's result, or any tool's error, whose serialized
/// [`CallToolResult`] is larger than `max_bytes` with a tool error telling
/// the agent how to narrow the call.
///
/// The result is measured as it streams, without building its serialization.
/// When even the diagnostic exceeds `max_bytes`, the error is a fixed short
/// text instead.
pub(super) fn enforce_response_budget(result: CallToolResult, max_bytes: usize) -> CallToolResult {
    let Some(size) = serialized_len(&result) else {
        return CallToolResult::error(vec![ContentBlock::text(
            "failed to serialize the tool result",
        )]);
    };
    if size <= max_bytes {
        return result;
    }
    let body = serde_json::json!({
        "error": "response_too_large",
        "bytes": size,
        "limit": max_bytes,
        "hint": HINT,
    });
    let replacement = CallToolResult::error(vec![ContentBlock::text(body.to_string())]);
    if serialized_len(&replacement).is_some_and(|replacement_size| replacement_size <= max_bytes) {
        replacement
    } else {
        CallToolResult::error(vec![ContentBlock::text(TOO_LARGE)])
    }
}

/// What the agent should know when a write's result is too large.
const WRITE_NOTE: &str = "the call succeeded and only its result was too large to return; do not repeat it. Read the record back with a get or list tool";

/// The members of a written record its receipt keeps, when they are short.
const RECEIPT_KEYS: [&str; 5] = ["id", "name", "title", "status", "isValid"];

/// The longest string a receipt keeps, in bytes.
const RECEIPT_STRING_LIMIT: usize = 256;

/// Replaces the success of a tool that is not read-only, when it is larger
/// than `max_bytes`, with a receipt that says the call took effect.
///
/// An error here would read as a failed write and invite a second one. The
/// receipt keeps the shape the tool's output schema declares: a record keeps
/// its id, name and status, a list keeps its count and each item's id and test
/// outcome. The items are dropped when they do not fit, and a limit too small
/// for any of it leaves a short text, the one result without structured content.
pub(super) fn enforce_write_budget(result: CallToolResult, max_bytes: usize) -> CallToolResult {
    let Some(size) = serialized_len(&result).filter(|size| *size > max_bytes) else {
        return result;
    };
    let written = result.structured_content.unwrap_or_default();
    [Items::Kept, Items::Dropped]
        .into_iter()
        .filter_map(|items| {
            let mut receipt = receipt_of(&written, items);
            receipt.insert(
                "response_omitted".to_owned(),
                serde_json::json!({"bytes": size, "limit": max_bytes, "note": WRITE_NOTE}),
            );
            ToolOutput::new(&receipt).into_result().ok()
        })
        .find(|bounded| serialized_len(bounded).is_some_and(|length| length <= max_bytes))
        .unwrap_or_else(|| CallToolResult::success(vec![ContentBlock::text(WRITE_NOTE)]))
}

/// The members of a list's item its receipt keeps: which record it is, and
/// whether a provider test passed.
const ITEM_KEYS: [&str; 2] = ["id", "isValid"];

/// Whether a list's receipt names its items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Items {
    Kept,
    Dropped,
}

/// The members of `written` a receipt keeps.
fn receipt_of(written: &Value, kept: Items) -> Map<String, Value> {
    let mut receipt = short_members(written, &RECEIPT_KEYS);
    if let Some(count) = written.get("count") {
        receipt.insert("count".to_owned(), count.clone());
    }
    if let Some(items) = written.get("items").and_then(Value::as_array) {
        let items = match kept {
            Items::Kept => items
                .iter()
                .map(|item| Value::Object(short_members(item, &ITEM_KEYS)))
                .collect(),
            Items::Dropped => Vec::new(),
        };
        receipt.insert("items".to_owned(), Value::Array(items));
    }
    receipt
}

/// The members of `record` named by `keys` that are scalars and not long
/// strings.
fn short_members(record: &Value, keys: &[&str]) -> Map<String, Value> {
    keys.iter()
        .filter_map(|key| Some(((*key).to_owned(), record.get(key)?.clone())))
        .filter(|(_, value)| match value {
            Value::String(text) => text.len() <= RECEIPT_STRING_LIMIT,
            Value::Bool(_) | Value::Number(_) => true,
            Value::Null | Value::Array(_) | Value::Object(_) => false,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use rmcp::model::{CallToolResult, ContentBlock};
    use serde_json::{Value, json};

    use super::{
        ByteCount, enforce_response_budget, enforce_write_budget, serialized_len,
        serialized_len_into,
    };

    use crate::tools::catalogue::entries;

    /// The success a tool returns for `value`.
    fn success(value: Value) -> CallToolResult {
        let mut result = CallToolResult::success(vec![ContentBlock::text(value.to_string())]);
        result.structured_content = Some(value);
        result
    }

    #[test]
    fn an_oversized_write_becomes_a_receipt_of_what_was_written() {
        let blob = "x".repeat(4096);
        for (written, kept) in [
            (
                json!({"id": 9, "name": "ManualImport", "status": "queued", "title": blob, "body": {"id": 1}}),
                json!({"id": 9, "name": "ManualImport", "status": "queued"}),
            ),
            (
                json!({"count": 2, "items": [{"id": 1, "title": blob}, {"id": 2}]}),
                json!({"count": 2, "items": [{"id": 1}, {"id": 2}]}),
            ),
            (
                json!({"count": 2, "items": [
                    {"id": 1, "isValid": true, "name": "a"},
                    {"id": 2, "isValid": false, "name": blob},
                ]}),
                json!({"count": 2, "items": [{"id": 1, "isValid": true}, {"id": 2, "isValid": false}]}),
            ),
        ] {
            let result = enforce_write_budget(success(written), 1024);
            assert_eq!(result.is_error, Some(false));
            assert!(serialized_len(&result).unwrap() <= 1024);
            assert_eq!(
                serde_json::from_str::<Value>(text(&result)).unwrap(),
                *result.structured_content.as_ref().unwrap()
            );
            let mut receipt = result.structured_content.unwrap();
            let omitted = receipt
                .as_object_mut()
                .unwrap()
                .remove("response_omitted")
                .unwrap();
            assert_eq!(omitted["limit"], 1024);
            assert!(omitted["note"].as_str().unwrap().contains("do not repeat"));
            assert_eq!(receipt, kept);
        }
    }

    /// A receipt keeps `count` and `items` and adds a member, so a tool whose
    /// output schema asks for more, or forbids more, would answer outside it.
    #[test]
    fn a_write_receipt_has_all_that_an_output_schema_requires() {
        for entry in entries().into_iter().filter(|entry| !entry.read_only) {
            let name = &entry.tool.name;
            let schema = entry.tool.output_schema.expect("an output schema");
            let schema = Value::Object((*schema).clone());
            let item = schema
                .pointer("/properties/items/items/$ref")
                .and_then(Value::as_str)
                .and_then(|path| schema.pointer(path.trim_start_matches('#')));
            for (object, kept) in [(Some(&schema), &["count", "items"][..]), (item, &[])] {
                let Some(object) = object else { continue };
                assert_ne!(object.get("additionalProperties"), Some(&json!(false)));
                for required in object
                    .get("required")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    assert!(
                        required.as_str().is_some_and(|key| kept.contains(&key)),
                        "{name} requires {required}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_write_receipt_drops_the_ids_that_do_not_fit_then_everything() {
        let items: Vec<Value> = (0..500).map(|id| json!({"id": id})).collect();
        let written = success(json!({"count": 500, "items": items}));
        let fitted = enforce_write_budget(written.clone(), 1024);
        let receipt = fitted.structured_content.as_ref().unwrap();
        assert_eq!(receipt["count"], 500);
        assert_eq!(receipt["items"], json!([]));

        let tiny = enforce_write_budget(written.clone(), 16);
        assert_eq!(tiny.is_error, Some(false));
        assert!(text(&tiny).contains("do not repeat"));

        let whole = serialized_len(&written).unwrap();
        assert_eq!(enforce_write_budget(written.clone(), whole), written);
    }

    fn text(result: &CallToolResult) -> &str {
        &result.content[0].as_text().expect("text content").text
    }

    #[test]
    fn a_result_within_the_limit_passes_unchanged() {
        let result = CallToolResult::success(vec![ContentBlock::text("{\"ok\":true}")]);
        let size = serde_json::to_vec(&result).unwrap().len();
        for limit in [size, size + 1] {
            assert_eq!(enforce_response_budget(result.clone(), limit), result);
        }
    }

    #[test]
    fn the_whole_result_is_measured_exactly() {
        let mut result = CallToolResult::success(vec![ContentBlock::text("café \"x\"\n")]);
        result.structured_content = Some(json!({"blob": "y".repeat(100)}));
        assert_eq!(
            serialized_len(&result),
            Some(serde_json::to_vec(&result).unwrap().len())
        );
    }

    #[test]
    fn an_oversized_success_or_error_becomes_response_too_large() {
        let mut success = CallToolResult::success(vec![ContentBlock::text("x".repeat(2048))]);
        success.structured_content = Some(json!({"blob": "x".repeat(2048)}));
        let error = CallToolResult::error(vec![ContentBlock::text("x".repeat(2048))]);
        for original in [success, error] {
            let bytes = serde_json::to_vec(&original).unwrap().len();
            let guarded = enforce_response_budget(original, 1024);
            assert_eq!(guarded.is_error, Some(true));
            assert!(guarded.structured_content.is_none());
            assert_eq!(
                serde_json::from_str::<Value>(text(&guarded)).unwrap(),
                json!({
                    "error": "response_too_large",
                    "bytes": bytes,
                    "limit": 1024,
                    "hint": "narrow the call: pass a smaller page_size, a filter, or use a get tool",
                })
            );
        }
    }

    #[test]
    fn a_limit_too_small_for_the_diagnostic_keeps_a_short_error() {
        let original = CallToolResult::success(vec![ContentBlock::text("x".repeat(2048))]);
        let guarded = enforce_response_budget(original, 16);
        assert_eq!(guarded.is_error, Some(true));
        assert_eq!(text(&guarded), "response_too_large");
    }

    /// A writer that counts the bytes it receives and the writes that carry
    /// them, keeping none of them.
    #[derive(Default)]
    struct CountingWriter {
        bytes: usize,
        largest_write: usize,
    }

    impl std::io::Write for CountingWriter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.bytes = self.bytes.saturating_add(buf.len());
            self.largest_write = self.largest_write.max(buf.len());
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn measuring_streams_the_result_without_building_its_serialization() {
        let blob = "x".repeat(70 * 1024);
        let mut result = CallToolResult::success(vec![ContentBlock::text(blob.clone())]);
        result.structured_content = Some(json!({"blob": blob}));
        let counted = serialized_len_into(&result, CountingWriter::default()).unwrap();
        assert_eq!(counted.bytes, serialized_len(&result).unwrap());
        // The serializer hands over pieces of the result, never the whole
        // serialized document at once.
        assert!(counted.bytes > 140 * 1024);
        assert!(
            counted.largest_write <= blob.len(),
            "{}",
            counted.largest_write
        );
        assert_eq!(size_of::<ByteCount>(), size_of::<usize>());
    }
}
