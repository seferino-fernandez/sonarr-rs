//! Which provider `fields[]` entries hold a secret.
//!
//! Sonarr marks each provider field with a privacy level. Every level but
//! `normal` is presented masked: `password` and `apiKey`, which Sonarr masks
//! itself, `userName`, and any level this client does not know. A field
//! whose `name` is a sensitive key is masked whatever its privacy, which
//! covers the OAuth tokens Sonarr marks `normal`.
//!
//! Sonarr restores the stored value only for `password` and `apiKey` fields
//! when the mask is sent back, so those are the only fields a masked update
//! may keep.

use serde_json::{Map, Value};

use super::keys::is_sensitive_key;
use crate::models::{Field, PrivacyLevel};

/// Whether a privacy level marks a value presented masked.
fn is_secret_privacy(privacy: &PrivacyLevel) -> bool {
    !matches!(privacy, PrivacyLevel::Normal)
}

/// Whether the provider field JSON object `field` holds a secret `value`.
pub(super) fn is_secret_field_object(field: &Map<String, Value>) -> bool {
    let privacy = field
        .get("privacy")
        .and_then(Value::as_str)
        .is_some_and(|privacy| privacy != "normal");
    let name = field
        .get("name")
        .and_then(Value::as_str)
        .is_some_and(is_sensitive_key);
    privacy || name
}

/// Whether a typed provider field holds a secret `value`.
pub(super) fn is_secret_field(field: &Field) -> bool {
    field.privacy.as_ref().is_some_and(is_secret_privacy)
        || field.name.as_deref().is_some_and(is_sensitive_key)
}

/// Whether Sonarr keeps a typed field's stored value when the mask is sent
/// back: its privacy is `password` or `apiKey`.
pub(super) fn is_restored_by_server(field: &Field) -> bool {
    matches!(
        field.privacy,
        Some(PrivacyLevel::Password | PrivacyLevel::ApiKey)
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{is_restored_by_server, is_secret_field, is_secret_field_object};
    use crate::models::Field;

    fn field(value: serde_json::Value) -> Field {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn every_privacy_but_normal_and_every_sensitive_name_is_secret() {
        for (object, secret, restored) in [
            (json!({"name": "a", "privacy": "password"}), true, true),
            (json!({"name": "a", "privacy": "apiKey"}), true, true),
            (json!({"name": "a", "privacy": "userName"}), true, false),
            (json!({"name": "a", "privacy": "futureLevel"}), true, false),
            (
                json!({"name": "accessToken", "privacy": "normal"}),
                true,
                false,
            ),
            (json!({"name": "apiKey"}), true, false),
            (
                json!({"name": "baseUrl", "privacy": "normal"}),
                false,
                false,
            ),
            (json!({"value": 1}), false, false),
        ] {
            assert_eq!(
                is_secret_field_object(object.as_object().unwrap()),
                secret,
                "{object}"
            );
            assert_eq!(is_secret_field(&field(object.clone())), secret, "{object}");
            assert_eq!(
                is_restored_by_server(&field(object.clone())),
                restored,
                "{object}"
            );
        }
    }
}
