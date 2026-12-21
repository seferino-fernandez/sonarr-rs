//! Bounds the serialized size of a whole tool result.

use rmcp::model::{CallToolResult, ContentBlock};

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

/// Replaces a tool result, success or error, whose serialized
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

#[cfg(test)]
mod tests {
    use rmcp::model::{CallToolResult, ContentBlock};
    use serde_json::{Value, json};

    use super::{ByteCount, enforce_response_budget, serialized_len, serialized_len_into};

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
