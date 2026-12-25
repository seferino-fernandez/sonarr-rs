//! Refuses a provider create that still holds the mask Sonarr itself sends.
//!
//! Sonarr's API returns [`SONARR_MASK`] in place of the value of every
//! `password` and `apiKey` provider field, and keeps the stored value when an
//! update sends the mask back. This client passes the mask through unchanged in
//! both directions. Only a create refuses it, because a create has no stored
//! value to keep.

use crate::models;
use crate::{Error, Result};

/// What Sonarr's API sends in place of a stored `password` or `apiKey` value.
const SONARR_MASK: &str = "********";

/// Whether `value` is [`SONARR_MASK`] alone.
fn is_masked(value: &serde_json::Value) -> bool {
    value.as_str() == Some(SONARR_MASK)
}

/// Rejects a provider create whose `fields[]` still hold Sonarr's mask, before
/// any request. On update Sonarr keeps the stored secret for a masked field, but
/// a create has nothing stored, so the mask would be saved as the secret itself.
/// `kind` names the provider for the message; each masked field is named by its
/// `name`, or by its index when unnamed.
pub(super) fn reject_masked_fields(kind: &str, fields: &[models::Field]) -> Result<()> {
    let masked: Vec<String> = fields
        .iter()
        .enumerate()
        .filter(|(_, field)| field.value.as_ref().is_some_and(is_masked))
        .map(|(index, field)| match field.name.as_deref() {
            Some(name) if !name.is_empty() => name.to_owned(),
            _ => format!("fields[{index}]"),
        })
        .collect();
    if masked.is_empty() {
        return Ok(());
    }
    let field = masked.join(", ");
    Err(Error::invalid_input(
        field.clone(),
        format!(
            "cannot create {kind}: Sonarr's mask \"{SONARR_MASK}\" in field(s) {field}; \
             a masked value cannot be created, copy the real secret in"
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::is_masked;

    #[test]
    fn is_masked_matches_only_the_exact_mask() {
        assert!(is_masked(&serde_json::json!("********")));
        assert!(!is_masked(&serde_json::json!("*******")));
        assert!(!is_masked(&serde_json::json!("********x")));
        assert!(!is_masked(&serde_json::json!(8)));
        assert!(!is_masked(&serde_json::Value::Null));
    }
}
