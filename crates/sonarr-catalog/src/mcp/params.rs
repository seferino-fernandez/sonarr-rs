//! Argument shapes many tools share, and decoding of whole-resource
//! arguments.

use schemars::JsonSchema;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use sonarr_core::requests::Ids;

use super::Invalid;

/// Arguments of a tool that targets one resource by id.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IdParams<Id> {
    /// The resource's id, as its list tool returns it.
    pub id: Id,
}

/// Arguments of a tool that sends one whole resource.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResourceParams {
    /// The whole resource, as the matching get or list tool returns it,
    /// edited; an update keeps its `id`.
    pub resource: Value,
}

/// Arguments of a list tool whose only input chooses compact or whole
/// records.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VerboseParams {
    /// Return whole records instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

/// Decodes the whole-resource argument `name` as a `what`, naming the first
/// failing path but never a submitted value or serde's text.
pub(super) fn decode<T: DeserializeOwned>(
    value: Value,
    name: &str,
    what: &str,
) -> Result<T, Invalid> {
    serde_path_to_error::deserialize(value).map_err(|error| {
        let path = error.path().to_string();
        if path == "." {
            Invalid(format!("{name}: not a valid {what}"))
        } else {
            Invalid(format!("{name}: not a valid {what} at {path}"))
        }
    })
}

/// Decodes an object argument `name` as a `what`, refusing any other JSON
/// type first.
pub(super) fn decode_object<T: DeserializeOwned>(
    value: Value,
    name: &str,
    what: &str,
) -> Result<T, Invalid> {
    if !value.is_object() {
        return Err(Invalid(format!("{name} must be a JSON object ({what})")));
    }
    decode(value, name, what)
}

/// Decodes a non-empty array argument `name` of `what`s, refusing any other
/// JSON type or an element that is not an object first.
pub(super) fn decode_objects<T: DeserializeOwned>(
    value: Value,
    name: &str,
    what: &str,
) -> Result<Vec<T>, Invalid> {
    let Value::Array(items) = value else {
        return Err(Invalid(format!("{name} must be a JSON array of {what}s")));
    };
    if items.is_empty() {
        return Err(Invalid(format!("{name} must contain at least one {what}")));
    }
    if !items.iter().all(Value::is_object) {
        return Err(Invalid(format!(
            "every {name} element must be a JSON object ({what})"
        )));
    }
    decode(Value::Array(items), name, what)
}

/// The ids of a list argument `name` that must not be empty.
pub(super) fn ids<T>(name: &'static str, ids: Vec<T>) -> Result<Vec<T>, Invalid> {
    Ok(Ids::new(name, ids)?.into_vec())
}

/// An id argument whose type depends on another argument, so it decodes as
/// a plain integer that must be positive.
struct Positive(i32);

impl<'de> Deserialize<'de> for Positive {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let id = i32::deserialize(deserializer)?;
        if id < 1 {
            return Err(serde::de::Error::custom("must be a positive integer"));
        }
        Ok(Self(id))
    }
}

/// Decodes a positive id.
pub(super) fn positive<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<i32, D::Error> {
    Positive::deserialize(deserializer).map(|id| id.0)
}

/// Decodes a list of positive ids.
pub(super) fn positives<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<i32>, D::Error> {
    Vec::<Positive>::deserialize(deserializer).map(|ids| ids.into_iter().map(|id| id.0).collect())
}

/// The default of an include flag that is on unless turned off.
pub(super) const fn default_true() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use sonarr_core::models::TagResource;

    use super::{decode_object, decode_objects, ids};

    const SENTINEL: &str = "SENTINEL";

    #[test]
    fn a_resource_refusal_names_the_path_and_never_the_value() {
        let refusal = decode_object::<TagResource>(json!({"id": SENTINEL}), "resource", "tag")
            .unwrap_err()
            .0;
        assert_eq!(refusal, "resource: not a valid tag at id");
        let not_object = decode_object::<TagResource>(json!([SENTINEL]), "resource", "tag")
            .unwrap_err()
            .0;
        assert_eq!(not_object, "resource must be a JSON object (tag)");
    }

    #[test]
    fn a_resource_list_must_be_a_non_empty_array_of_objects() {
        for (value, refusal) in [
            (json!({}), "resource must be a JSON array of tags"),
            (json!([]), "resource must contain at least one tag"),
            (
                json!([{}, 1]),
                "every resource element must be a JSON object (tag)",
            ),
        ] {
            let error = decode_objects::<TagResource>(value, "resource", "tag").unwrap_err();
            assert_eq!(error.0, refusal);
        }
        let tags = decode_objects::<TagResource>(json!([{"id": 1}]), "resource", "tag").unwrap();
        assert_eq!(tags.len(), 1);
    }

    #[test]
    fn a_kind_dependent_id_decodes_only_when_positive() {
        #[derive(Debug, serde::Deserialize)]
        struct Args {
            #[serde(deserialize_with = "super::positive")]
            id: i32,
            #[serde(deserialize_with = "super::positives")]
            ids: Vec<i32>,
        }
        let args: Args = serde_json::from_value(json!({"id": 1, "ids": [1, 2]})).unwrap();
        assert_eq!((args.id, args.ids), (1, vec![1, 2]));
        for refused in [
            json!({"id": 0, "ids": [1]}),
            json!({"id": 1, "ids": [1, -1]}),
        ] {
            let error = serde_json::from_value::<Args>(refused).unwrap_err();
            assert_eq!(error.to_string(), "must be a positive integer");
        }
    }

    #[test]
    fn an_id_list_must_not_be_empty() {
        assert_eq!(ids("ids", vec![1]).unwrap(), [1]);
        let refusal = ids::<i32>("ids", Vec::new()).unwrap_err().0;
        assert_eq!(refusal, "ids must contain at least one id");
    }
}
