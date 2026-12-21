//! Masks credentials in JSON.

use std::borrow::Cow;

use serde_json::Value;

use super::REDACTION_MASK;
use super::keys::is_sensitive_key;
use super::secret_properties::is_secret_field_object;
use super::secrets::Secrets;

/// Masks credentials in `value` in place, visiting each node once.
///
/// The `value` of a provider field object that holds a secret, and the value
/// under any sensitive key, become the string [`REDACTION_MASK`] whatever
/// their JSON type; their keys stay and `null` stays `null`. Every other
/// string gets [`Secrets::redact_text`].
pub(crate) fn redact_json(value: &mut Value, secrets: &Secrets) {
    match value {
        Value::Array(values) => {
            for item in values {
                redact_json(item, secrets);
            }
        }
        Value::Object(object) => {
            let secret_field = is_secret_field_object(object);
            for (key, member) in object.iter_mut() {
                let masked = is_sensitive_key(key) || (secret_field && key == "value");
                if masked && !member.is_null() {
                    *member = Value::String(REDACTION_MASK.to_owned());
                } else {
                    redact_json(member, secrets);
                }
            }
        }
        Value::String(text) => {
            if let Cow::Owned(redacted) = secrets.redact_text(text) {
                *text = redacted;
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// Writes `value` for `Debug` as its JSON with credentials masked by
/// [`redact_json`], so secret-bearing models never print a secret.
pub(crate) fn fmt_redacted<T: serde::Serialize>(
    name: &str,
    value: &T,
    formatter: &mut std::fmt::Formatter<'_>,
) -> std::fmt::Result {
    match serde_json::to_value(value) {
        Ok(mut json) => {
            redact_json(&mut json, &Secrets::default());
            formatter.debug_tuple(name).field(&json).finish()
        }
        Err(_) => formatter.debug_tuple(name).field(&"<unprintable>").finish(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::redact_json;
    use crate::redact::Secrets;

    #[test]
    fn masks_secret_fields_sensitive_keys_and_strings() {
        let mut value = json!({
            "fields": [
                {"name": "apiKey", "value": 42, "privacy": "apiKey"},
                {"name": "host", "value": "h", "privacy": "normal"},
                {"name": "user", "value": null, "privacy": "userName"}
            ],
            "nested": {"Client_Secret": ["a"], "url": "http://h/?token=t"}
        });
        redact_json(&mut value, &Secrets::default());
        assert_eq!(
            value,
            json!({
                "fields": [
                    {"name": "apiKey", "value": "********", "privacy": "apiKey"},
                    {"name": "host", "value": "h", "privacy": "normal"},
                    {"name": "user", "value": null, "privacy": "userName"}
                ],
                "nested": {"Client_Secret": "********", "url": "http://h/?token=********"}
            })
        );
    }
}
