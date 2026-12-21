//! CSV written row by row straight to the output stream.

use std::io::{self, Write};

/// Writes CSV records to a stream as they come, quoting fields as RFC 4180 needs.
pub(crate) struct CsvWriter<'w> {
    out: &'w mut dyn Write,
}

impl<'w> CsvWriter<'w> {
    /// Writes records to `out`.
    pub(crate) fn new(out: &'w mut dyn Write) -> Self {
        Self { out }
    }

    /// Writes one record and its line ending.
    pub(crate) fn row<'f>(&mut self, fields: impl IntoIterator<Item = &'f str>) -> io::Result<()> {
        for (index, field) in fields.into_iter().enumerate() {
            if index != 0 {
                self.out.write_all(b",")?;
            }
            write_field(self.out, field)?;
        }
        self.out.write_all(b"\n")
    }
}

/// Quotes a field holding a separator, quote or line break, and one with
/// leading or trailing spaces, which many readers would otherwise trim.
fn write_field(out: &mut dyn Write, field: &str) -> io::Result<()> {
    let needs_quotes =
        field.contains([',', '"', '\n', '\r']) || field.starts_with(' ') || field.ends_with(' ');
    if !needs_quotes {
        return out.write_all(field.as_bytes());
    }
    out.write_all(b"\"")?;
    out.write_all(field.replace('"', "\"\"").as_bytes())?;
    out.write_all(b"\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(value: &str) -> String {
        let mut bytes = Vec::new();
        CsvWriter::new(&mut bytes).row([value]).unwrap();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn plain_fields_are_bare() {
        assert_eq!(field("hello"), "hello\n");
        assert_eq!(field(""), "\n");
        assert_eq!(field("in side"), "in side\n");
    }

    #[test]
    fn special_characters_are_quoted() {
        assert_eq!(field("a,b"), "\"a,b\"\n");
        assert_eq!(field(r#"say "hi""#), "\"say \"\"hi\"\"\"\n");
        assert_eq!(field("line1\nline2"), "\"line1\nline2\"\n");
        assert_eq!(field("a\rb"), "\"a\rb\"\n");
    }

    #[test]
    fn edge_spaces_are_quoted() {
        assert_eq!(field(" lead"), "\" lead\"\n");
        assert_eq!(field("trail "), "\"trail \"\n");
    }

    #[test]
    fn fields_are_separated_by_commas() {
        let mut bytes = Vec::new();
        CsvWriter::new(&mut bytes).row(["a", "b,c", "d"]).unwrap();
        assert_eq!(bytes, b"a,\"b,c\",d\n");
    }
}
