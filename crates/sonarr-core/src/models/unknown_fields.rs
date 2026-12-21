//! Top-level properties kept from a response without a typed field.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Holds JSON properties a resource received but does not model.
///
/// The properties serialize back unchanged next to the typed fields, so a
/// resource read from Sonarr and saved again keeps settings a newer Sonarr
/// added. They are not typed API: their names and values can change with the
/// server version. `Debug` output masks credential-like values.
///
/// Resources fill this only by deserialization, which never puts a property
/// the resource models into it. There is deliberately no conversion from a
/// map: a hand-built map could hold a modeled key, which would then serialize
/// twice and could override the typed field.
///
/// # Examples
///
/// ```
/// use sonarr_core::models::TagResource;
///
/// # fn main() -> Result<(), serde_json::Error> {
/// let tag: TagResource = serde_json::from_value(serde_json::json!({
///     "id": 1,
///     "label": "anime",
///     "color": "blue"
/// }))?;
/// assert_eq!(tag.extra.get("color"), Some(&serde_json::json!("blue")));
/// assert_eq!(serde_json::to_value(&tag)?["color"], "blue");
/// # Ok(())
/// # }
/// ```
///
/// There is no conversion from a map, so this does not compile:
///
/// ```compile_fail
/// let _ = sonarr_core::models::UnknownFields::from(serde_json::Map::new());
/// ```
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UnknownFields(Map<String, Value>);

impl UnknownFields {
    /// Returns the value kept for `key`, if any.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }

    /// Reports whether a value is kept for `key`.
    #[must_use]
    pub fn contains_key(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    /// Iterates over the kept property names, in order.
    pub fn keys(&self) -> serde_json::map::Keys<'_> {
        self.0.keys()
    }

    /// Iterates over the kept properties, in order.
    pub fn iter(&self) -> serde_json::map::Iter<'_> {
        self.0.iter()
    }

    /// Reports whether no properties were kept.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns the number of kept properties.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Removes the value kept for `key` and returns it.
    pub(crate) fn remove(&mut self, key: &str) -> Option<Value> {
        self.0.remove(key)
    }

    /// Masks credential-like values in place, leaving typed fields alone.
    pub(crate) fn scrub_secrets(&mut self) {
        let mut value = Value::Object(std::mem::take(&mut self.0));
        crate::redact::redact_json(&mut value, &crate::redact::Secrets::default());
        if let Value::Object(properties) = value {
            self.0 = properties;
        }
    }
}

impl<'a> IntoIterator for &'a UnknownFields {
    type Item = (&'a String, &'a Value);
    type IntoIter = serde_json::map::Iter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl std::fmt::Debug for UnknownFields {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut scrubbed = self.clone();
        scrubbed.scrub_secrets();
        formatter
            .debug_tuple("UnknownFields")
            .field(&scrubbed.0)
            .finish()
    }
}
