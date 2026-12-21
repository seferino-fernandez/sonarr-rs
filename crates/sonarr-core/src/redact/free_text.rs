//! Masks credentials in free text such as an error body or a string value.

use std::borrow::Cow;
use std::ops::Range;

use super::REDACTION_MASK;
use super::keys::{KeyKind, classify_key};
use super::url::{path_secret, scan_while, user_info};

/// Masks credentials in `text`, borrowing it when nothing is masked.
///
/// Masks the values of `key=value`, `key: value` and JSON `"key": "value"`
/// pairs whose key names a secret; the rest of the line after a credential
/// header such as `Authorization:`; the user information of URLs; and path
/// segments that embed a key.
///
/// Each byte is read a bounded number of times, so redaction is linear in
/// the length of `text`. It does not know the configured API key; use
/// [`Secrets::redact_text`](super::Secrets::redact_text) for that.
///
/// # Examples
///
/// ```
/// use sonarr_core::redact::redact_text;
///
/// assert_eq!(redact_text("rejected apikey=test-key"), "rejected apikey=********");
/// assert_eq!(redact_text("nothing to hide"), "nothing to hide");
/// ```
#[must_use]
pub fn redact_text(text: &str) -> Cow<'_, str> {
    let masks = secret_ranges(text.as_bytes());
    if masks.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut redacted = String::with_capacity(text.len());
    let mut kept_from = 0;
    for mask in masks {
        redacted.push_str(text.get(kept_from..mask.start).unwrap_or_default());
        redacted.push_str(REDACTION_MASK);
        kept_from = mask.end;
    }
    redacted.push_str(text.get(kept_from..).unwrap_or_default());
    Cow::Owned(redacted)
}

/// The byte ranges of `text` to mask, in order and without overlap.
///
/// Every range starts just after an ASCII byte and ends at an ASCII byte or
/// the end of `text`, so it lies on character boundaries of UTF-8 text.
fn secret_ranges(text: &[u8]) -> Vec<Range<usize>> {
    let mut masks = Vec::new();
    let mut at = 0;
    while let Some(&byte) = text.get(at) {
        if is_key_byte(byte) {
            let word_end = scan_while(text, at, is_key_byte);
            let word = text.get(at..word_end).unwrap_or_default();
            let mask = classify_key(word)
                .and_then(|kind| value_after_key(text, word_end, kind))
                .or_else(|| path_secret(text, at, word_end));
            at = word_end;
            if let Some(mask) = mask {
                at = mask.end;
                masks.push(mask);
            }
        } else if text.get(at..).is_some_and(|rest| rest.starts_with(b"://")) {
            at = at.saturating_add(3);
            if let Some(mask) = user_info(text, at) {
                at = mask.end;
                masks.push(mask);
            }
        } else {
            at = at.saturating_add(1);
        }
    }
    masks
}

/// Whether `byte` can be part of a key name; `%` lets a percent-encoded
/// separator such as `api%5Fkey` stay one name.
fn is_key_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'%')
}

/// Whether `byte` ends a secret value that is not quoted.
fn ends_unquoted_value(byte: u8) -> bool {
    byte.is_ascii_whitespace()
        || matches!(
            byte,
            b'&' | b';'
                | b','
                | b'"'
                | b'\''
                | b'\\'
                | b'<'
                | b'>'
                | b'#'
                | b'('
                | b')'
                | b'['
                | b']'
                | b'{'
                | b'}'
        )
}

/// The range of the value after a secret key name that ends at `at`, when a
/// `=` or `:` separator and a non-empty value follow it.
///
/// A quoted key's closing quote, plain or backslash-escaped as in JSON
/// embedded in a string, may sit between the name and the separator.
fn value_after_key(text: &[u8], at: usize, kind: KeyKind) -> Option<Range<usize>> {
    let after_key = text.get(at..)?;
    let mut at = if after_key.starts_with(b"\\\"") {
        at.saturating_add(2)
    } else if after_key.starts_with(b"\"") || after_key.starts_with(b"'") {
        at.saturating_add(1)
    } else {
        at
    };
    at = scan_while(text, at, |byte| matches!(byte, b' ' | b'\t'));
    if !matches!(text.get(at), Some(b'=' | b':')) {
        return None;
    }
    at = scan_while(text, at.saturating_add(1), |byte| {
        matches!(byte, b' ' | b'\t')
    });
    let rest = text.get(at..)?;
    let end = if rest.starts_with(b"\\\"") {
        at = at.saturating_add(2);
        find_escaped_quote(text, at)
    } else if let Some(&quote @ (b'"' | b'\'')) = rest.first() {
        at = at.saturating_add(1);
        find_closing_quote(text, at, quote)
    } else {
        match kind {
            KeyKind::Header => scan_while(text, at, |byte| !matches!(byte, b'\r' | b'\n')),
            KeyKind::Value => scan_while(text, at, |byte| !ends_unquoted_value(byte)),
        }
    };
    (end > at).then_some(at..end)
}

/// The position of the `quote` that closes a string starting at `start`,
/// skipping backslash-escaped bytes, or the end of `text` when unclosed.
fn find_closing_quote(text: &[u8], start: usize, quote: u8) -> usize {
    let mut at = start;
    while let Some(&byte) = text.get(at) {
        if byte == quote {
            return at;
        }
        at = at.saturating_add(if byte == b'\\' { 2 } else { 1 });
    }
    text.len()
}

/// The position of the `\"` that closes a backslash-escaped string starting
/// at `start`, or the end of `text` when unclosed.
fn find_escaped_quote(text: &[u8], start: usize) -> usize {
    text.get(start..)
        .unwrap_or_default()
        .windows(2)
        .position(|pair| pair == b"\\\"")
        .map_or(text.len(), |offset| start.saturating_add(offset))
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::redact_text;

    fn redacted(text: &str) -> String {
        redact_text(text).into_owned()
    }

    #[test]
    fn masks_secret_query_values_in_any_case_and_encoding() {
        assert_eq!(
            redacted("GET /api?apikey=s1&page=2&API_KEY=s2&Token=s3&passkey=s4&api%5Fkey=s5#top"),
            "GET /api?apikey=********&page=2&API_KEY=********&Token=********&passkey=********&api%5Fkey=********#top"
        );
    }

    #[test]
    fn masks_secret_json_string_values_including_camel_case_keys() {
        assert_eq!(
            redacted(r#"{"apiKey": "s1", "password":"s\"2", "clientSecret":"s3", "name":"n"}"#),
            r#"{"apiKey": "********", "password":"********", "clientSecret":"********", "name":"n"}"#
        );
    }

    #[test]
    fn masks_json_escaped_inside_a_string() {
        assert_eq!(
            redacted(r#"{"message":"bad body {\"apiKey\":\"s1\"}"}"#),
            r#"{"message":"bad body {\"apiKey\":\"********\"}"}"#
        );
    }

    #[test]
    fn masks_credential_header_values() {
        assert_eq!(
            redacted("X-Api-Key: s1\nAuthorization: Bearer s2\r\nCookie: a=s3; b=s4\nAccept: */*"),
            "X-Api-Key: ********\nAuthorization: ********\r\nCookie: ********\nAccept: */*"
        );
    }

    #[test]
    fn masks_url_user_info() {
        assert_eq!(
            redacted("proxy http://user:pa55@host:8080/path failed"),
            "proxy http://********@host:8080/path failed"
        );
    }

    #[test]
    fn masks_path_embedded_secrets() {
        assert_eq!(
            redacted("GET https://t.example/passkey/a1b2/announce and /api/0123456789abcdef0123/x"),
            "GET https://t.example/passkey/********/announce and /api/********/x"
        );
        assert_eq!(redacted("/api/v3/series/12"), "/api/v3/series/12");
    }

    #[test]
    fn borrows_text_without_secrets() {
        let text = "Series 5 not found; token expired at 12:00 for user@example";
        assert!(matches!(redact_text(text), Cow::Borrowed(t) if t == text));
    }

    #[test]
    fn handles_unterminated_values_at_the_end() {
        assert_eq!(redacted(r#"{"password":"s1"#), r#"{"password":"********"#);
        assert_eq!(redacted("?token="), "?token=");
        assert_eq!(redacted("https://user@"), "https://********@");
    }
}
