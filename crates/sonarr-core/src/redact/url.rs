//! Credentials a URL carries outside its query: user information and
//! secrets embedded as path segments.
//!
//! Every check reads a bounded run of bytes after its starting point, so the
//! free-text scanner that calls them stays linear.

use std::ops::Range;

use super::keys::classify_key;

/// The shortest path segment after `/api/` or `/rss/` that is taken for a
/// key, so version segments such as `v3` or `v2.0` are left alone.
const MIN_EMBEDDED_KEY_LEN: usize = 16;

/// The user information of the URL whose authority starts at `start`, just
/// after `://`, when it has any.
pub(super) fn user_info(text: &[u8], start: usize) -> Option<Range<usize>> {
    let end = scan_while(text, start, |byte| {
        !matches!(byte, b'/' | b'?' | b'#' | b'@' | b'"' | b'\'' | b'<' | b'>')
            && !byte.is_ascii_whitespace()
    });
    (end > start && text.get(end) == Some(&b'@')).then_some(start..end)
}

/// The path segment after the segment `word`, which ends at `word_end`, when
/// that segment is a secret: any segment after a sensitive key such as
/// `/passkey/<key>/`, or a key-like segment after `/api/` or `/rss/`.
///
/// `word` must be a whole path segment: preceded by `/` and followed by `/`.
pub(super) fn path_secret(text: &[u8], word_start: usize, word_end: usize) -> Option<Range<usize>> {
    let preceded = word_start
        .checked_sub(1)
        .and_then(|before| text.get(before))
        == Some(&b'/');
    if !preceded || text.get(word_end) != Some(&b'/') {
        return None;
    }
    let word = text.get(word_start..word_end)?;
    let start = word_end.saturating_add(1);
    let end = scan_while(text, start, |byte| {
        !matches!(
            byte,
            b'/' | b'?' | b'#' | b'&' | b'"' | b'\'' | b'<' | b'>' | b'\\'
        ) && !byte.is_ascii_whitespace()
    });
    let segment = text.get(start..end)?;
    let secret = if classify_key(word).is_some() {
        !segment.is_empty()
    } else if word.eq_ignore_ascii_case(b"api") || word.eq_ignore_ascii_case(b"rss") {
        looks_like_key(segment)
    } else {
        false
    };
    secret.then_some(start..end)
}

/// Whether a path segment looks like a generated key rather than a word or
/// version: long, alphanumeric and holding a digit.
fn looks_like_key(segment: &[u8]) -> bool {
    segment.len() >= MIN_EMBEDDED_KEY_LEN
        && segment.iter().all(u8::is_ascii_alphanumeric)
        && segment.iter().any(u8::is_ascii_digit)
}

/// The end of the run of bytes from `start` that satisfy `keep`.
pub(super) fn scan_while(text: &[u8], start: usize, keep: impl Fn(u8) -> bool) -> usize {
    text.get(start..)
        .unwrap_or_default()
        .iter()
        .position(|&byte| !keep(byte))
        .map_or(text.len(), |offset| start.saturating_add(offset))
}

#[cfg(test)]
mod tests {
    use super::{path_secret, user_info};

    fn masked_segment<'a>(text: &'a str, word: &str) -> Option<&'a str> {
        let start = text.find(&format!("/{word}/"))?.saturating_add(1);
        let range = path_secret(text.as_bytes(), start, start.saturating_add(word.len()))?;
        text.get(range)
    }

    #[test]
    fn masks_the_segment_after_a_sensitive_segment() {
        assert_eq!(
            masked_segment("https://t.example/PassKey/a1/announce", "PassKey"),
            Some("a1")
        );
        assert_eq!(masked_segment("/apikey/abc?x=1", "apikey"), Some("abc"));
        assert_eq!(masked_segment("/token//", "token"), None);
    }

    #[test]
    fn masks_only_key_like_segments_after_api_and_rss() {
        let key = "0123456789abcdef0123";
        assert_eq!(
            masked_segment(&format!("http://h/api/{key}/series"), "api"),
            Some(key)
        );
        assert_eq!(masked_segment(&format!("/rss/{key}"), "rss"), Some(key));
        assert_eq!(masked_segment("http://h/api/v3/series", "api"), None);
        assert_eq!(masked_segment("/rss/missingepisodesfeed/", "rss"), None);
        assert_eq!(
            masked_segment("/series/0123456789abcdef0123", "series"),
            None
        );
    }

    #[test]
    fn finds_user_info_only_before_an_at_sign() {
        let text = b"http://user:pass@host/";
        assert_eq!(user_info(text, 7), Some(7..16));
        assert_eq!(user_info(b"http://host/a@b", 7), None);
        assert_eq!(user_info(b"http://@host", 7), None);
    }
}
