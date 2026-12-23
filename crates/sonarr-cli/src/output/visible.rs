//! Text from Sonarr made safe to print to a terminal.

use std::borrow::Cow;

/// `text` with each control character but the line break written as an
/// escape, such as `\u{1b}`, so a release title or an indexer's message
/// cannot move the cursor, recolour or retitle the terminal it is shown on.
///
/// Tables, cards and error text use it whether or not they are piped. JSON
/// and CSV do not: they are data, and JSON has its own escapes.
pub(crate) fn visible(text: &str) -> Cow<'_, str> {
    let hidden = |ch: char| ch.is_control() && ch != '\n';
    if !text.contains(hidden) {
        return Cow::Borrowed(text);
    }
    let mut shown = String::with_capacity(text.len());
    for ch in text.chars() {
        if hidden(ch) {
            shown.extend(ch.escape_default());
        } else {
            shown.push(ch);
        }
    }
    Cow::Owned(shown)
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::visible;

    #[test]
    fn control_characters_are_written_as_escapes() {
        assert_eq!(
            visible("a\u{1b}[31mb\u{7}\r\t\u{9b}2J\u{7f}"),
            r"a\u{1b}[31mb\u{7}\r\t\u{9b}2J\u{7f}"
        );
    }

    #[test]
    fn line_breaks_and_other_text_are_unchanged() {
        for text in ["", "BoJack 馬 é …\nnext", r"C:\tv\new"] {
            assert!(matches!(visible(text), Cow::Borrowed(same) if same == text));
        }
    }
}
