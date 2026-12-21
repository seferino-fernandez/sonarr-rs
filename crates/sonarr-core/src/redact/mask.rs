//! The one mask that replaces every credential in presented output.

/// The fixed mask every masked secret is replaced with.
///
/// It is the same mask Sonarr's own API writes over `password` and `apiKey`
/// fields. When a provider update carries this exact value in a secret field,
/// Sonarr keeps the stored secret, so a fetched, masked and resubmitted
/// resource does not overwrite the real value. A create has no stored secret
/// to fall back on, so [`SonarrClient`](crate::SonarrClient) rejects a create
/// whose fields hold the mask.
pub const REDACTION_MASK: &str = "********";

/// Returns `true` when `value` is the JSON string [`REDACTION_MASK`], and
/// `false` for any other string, a non-string value or `null`.
///
/// # Examples
///
/// ```
/// use sonarr_core::redact::{REDACTION_MASK, is_masked};
///
/// assert!(is_masked(&serde_json::json!(REDACTION_MASK)));
/// assert!(!is_masked(&serde_json::json!("real-secret")));
/// assert!(!is_masked(&serde_json::Value::Null));
/// ```
pub fn is_masked(value: &serde_json::Value) -> bool {
    value.as_str() == Some(REDACTION_MASK)
}
