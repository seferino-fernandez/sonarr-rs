//! The literal secrets a client knows, masked wherever they appear.

use std::borrow::Cow;

use secrecy::{ExposeSecret, SecretString};

use super::REDACTION_MASK;
use super::free_text::redact_text;

/// Literal secrets, such as the configured API key, that are masked wherever
/// they appear in output, on top of the pattern rules.
///
/// A client's are at [`SonarrClient::secrets`](crate::SonarrClient::secrets).
/// The default holds none, so only the pattern rules apply.
#[derive(Clone, Default)]
pub struct Secrets {
    literals: Vec<SecretString>,
}

impl Secrets {
    /// Secrets holding `api_key`; a blank key is ignored.
    #[must_use]
    pub fn new(api_key: SecretString) -> Self {
        let literals = if api_key.expose_secret().trim().is_empty() {
            Vec::new()
        } else {
            vec![api_key]
        };
        Self { literals }
    }

    /// Masks every literal secret in `text` and then applies the free-text
    /// rules of [`redact_text`](super::redact_text), borrowing `text` when
    /// nothing is masked.
    ///
    /// # Examples
    ///
    /// ```
    /// use sonarr_core::SecretString;
    /// use sonarr_core::redact::Secrets;
    ///
    /// let secrets = Secrets::new(SecretString::from("0123456789abcdef"));
    /// assert_eq!(
    ///     secrets.redact_text("key 0123456789abcdef, token=t"),
    ///     "key ********, token=********"
    /// );
    /// ```
    #[must_use]
    pub fn redact_text<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let mut text = Cow::Borrowed(text);
        for literal in &self.literals {
            let literal = literal.expose_secret();
            if text.contains(literal) {
                text = Cow::Owned(text.replace(literal, REDACTION_MASK));
            }
        }
        match text {
            Cow::Borrowed(text) => redact_text(text),
            Cow::Owned(text) => Cow::Owned(redact_text(&text).into_owned()),
        }
    }

    /// The length of the longest literal secret, in bytes.
    pub(crate) fn longest(&self) -> usize {
        self.literals
            .iter()
            .map(|literal| literal.expose_secret().len())
            .max()
            .unwrap_or_default()
    }
}

impl std::fmt::Debug for Secrets {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Secrets")
            .field("literals", &self.literals.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use secrecy::SecretString;

    use super::Secrets;

    const KEY: &str = "0123456789abcdef";

    #[test]
    fn masks_the_literal_wherever_it_appears() {
        let secrets = Secrets::new(SecretString::from(KEY));
        assert_eq!(
            secrets.redact_text("bad key 0123456789abcdef in path/0123456789abcdef"),
            "bad key ******** in path/********"
        );
    }

    #[test]
    fn blank_and_default_secrets_mask_by_pattern_only() {
        for secrets in [Secrets::new(SecretString::from("  ")), Secrets::default()] {
            assert_eq!(secrets.redact_text("plain body"), "plain body");
            assert_eq!(secrets.redact_text("token=t"), "token=********");
        }
    }

    #[test]
    fn debug_never_shows_a_literal() {
        let secrets = Secrets::new(SecretString::from(KEY));
        assert!(!format!("{secrets:?}").contains(KEY));
    }
}
