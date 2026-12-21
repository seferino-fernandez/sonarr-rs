//! Output that has passed through redaction exactly once.

use std::marker::PhantomData;

use serde::Serialize;
use serde_json::Value;

use super::json::redact_json;
use super::secrets::Secrets;

/// Data of type `T` serialized once and redacted once, ready to present.
///
/// [`Redacted::new`] is the only constructor, so a `Redacted<T>` never holds
/// unredacted data, and the original value cannot be recovered from it. It
/// serializes as the redacted JSON and, with the `schema` feature, has `T`'s
/// JSON schema.
///
/// # Examples
///
/// ```
/// use sonarr_core::redact::{Redacted, Secrets};
///
/// # fn main() -> Result<(), serde_json::Error> {
/// let data = serde_json::json!({
///     "fields": [{"name": "apiKey", "privacy": "apiKey", "value": "test-key"}],
///     "username": "operator"
/// });
/// let redacted = Redacted::new(&data, &Secrets::default())?;
///
/// assert_eq!(redacted.as_redacted_ref()["fields"][0]["value"], "********");
/// assert_eq!(redacted.as_redacted_ref()["username"], "operator");
/// # Ok(())
/// # }
/// ```
///
/// Neither the original value nor the JSON behind it can be taken out:
///
/// ```compile_fail,E0599
/// use sonarr_core::redact::{Redacted, Secrets};
///
/// # fn main() -> Result<(), serde_json::Error> {
/// let redacted = Redacted::new(&String::from("test-key"), &Secrets::default())?;
/// let original: String = redacted.into_inner();
/// # Ok(())
/// # }
/// ```
///
/// ```compile_fail,E0616
/// use sonarr_core::redact::{Redacted, Secrets};
///
/// # fn main() -> Result<(), serde_json::Error> {
/// let redacted = Redacted::new(&String::from("test-key"), &Secrets::default())?;
/// let value = redacted.value;
/// # Ok(())
/// # }
/// ```
pub struct Redacted<T> {
    value: Value,
    _type: PhantomData<fn() -> T>,
}

impl<T: Serialize> Redacted<T> {
    /// Serializes `data` once and masks every credential in it, including
    /// each of the literal `secrets`.
    ///
    /// # Errors
    ///
    /// Returns the [`serde_json::Error`] when `data` cannot be serialized to
    /// JSON, such as a map with non-string keys.
    pub fn new(data: &T, secrets: &Secrets) -> Result<Self, serde_json::Error> {
        let mut value = serde_json::to_value(data)?;
        redact_json(&mut value, secrets);
        Ok(Self {
            value,
            _type: PhantomData,
        })
    }
}

impl<T> Redacted<T> {
    /// Borrows the redacted JSON.
    #[must_use]
    pub const fn as_redacted_ref(&self) -> &Value {
        &self.value
    }

    /// Copies the redacted JSON.
    #[must_use]
    pub fn to_json_value(&self) -> Value {
        self.value.clone()
    }

    /// Serializes the redacted JSON as compact text.
    #[must_use]
    pub fn to_text(&self) -> String {
        self.value.to_string()
    }

    /// Moves the redacted JSON out with its compact text, serialized once,
    /// for an output that carries both without copying the value.
    #[must_use]
    pub fn into_parts(self) -> (Value, String) {
        let text = self.value.to_string();
        (self.value, text)
    }
}

impl<T> std::fmt::Debug for Redacted<T> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_tuple("Redacted")
            .field(&self.value)
            .finish()
    }
}

impl<T> Serialize for Redacted<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.value.serialize(serializer)
    }
}

#[cfg(feature = "schema")]
impl<T: schemars::JsonSchema> schemars::JsonSchema for Redacted<T> {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        T::schema_name()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        T::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        T::json_schema(generator)
    }

    fn inline_schema() -> bool {
        T::inline_schema()
    }
}
