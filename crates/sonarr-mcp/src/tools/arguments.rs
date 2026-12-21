//! Checks and decodes a tool call's arguments before anything with an effect
//! runs, so a malformed call never prompts the user and never reaches Sonarr.
//!
//! Refusals name the argument path and what it must be, in this crate's own
//! words: never a submitted value, because a value may be a credential, and
//! never serde's text.

use serde::de::DeserializeOwned;
use serde_json::Value;

/// The refusal of the first argument key the input schema does not declare.
pub(super) fn undeclared_key(arguments: &Value, declared: &[Box<str>]) -> Option<String> {
    let key = arguments
        .as_object()?
        .keys()
        .find(|key| !declared.iter().any(|declared| **declared == **key))?;
    Some(if declared.is_empty() {
        format!("invalid_arguments: unknown argument \"{key}\"; this tool takes no arguments")
    } else {
        format!(
            "invalid_arguments: unknown argument \"{key}\"; expected one of: {}",
            declared.join(", ")
        )
    })
}

/// Decodes `value` into `T`.
///
/// # Errors
///
/// Returns the failing argument path and what it must be.
pub(super) fn decode<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_path_to_error::deserialize(value).map_err(|error| {
        let path = error.path().to_string();
        let path = if path == "." { None } else { Some(path) };
        refusal(path, &error.inner().to_string())
    })
}

/// The refusal at `path`, `None` for the arguments object itself, of a
/// failure serde described as `message`.
///
/// serde's message is read only to learn the kind of failure and the names
/// the schema declares; the text returned is built here.
fn refusal(path: Option<String>, message: &str) -> String {
    let at = path.as_deref().unwrap_or("arguments");
    if let Some(field) = quoted(message, "missing field `") {
        return match path {
            Some(path) => format!("{path}.{field}: required"),
            None => format!("{field}: required"),
        };
    }
    if message.starts_with("unknown field `") {
        return format!("{at}: unknown key");
    }
    if message.starts_with("unknown variant ") {
        let accepted = message
            .split_once(", expected ")
            .map_or_default(|(_, expected)| backticked(expected));
        if !accepted.is_empty() {
            return format!("{at}: must be one of {}", accepted.join(", "));
        }
    }
    if let Some(expected) = message
        .strip_prefix("invalid type: ")
        .and_then(|rest| rest.split_once(", expected "))
        .map(|(_, expected)| expected)
    {
        return format!("{at}: must be {}", json_type(expected));
    }
    if message.starts_with("invalid value: ") {
        return format!("{at}: out of range");
    }
    if message.starts_with("invalid length ") {
        return format!("{at}: wrong number of items");
    }
    // A parameter type's own validation says what the value must be, in
    // words that never quote it.
    if let Some((_, rule)) = message.split_once("must ") {
        return format!("{at}: must {rule}");
    }
    format!("{at}: not a valid value; see the input schema")
}

/// The name serde quotes in backticks right after `prefix`.
fn quoted<'a>(message: &'a str, prefix: &str) -> Option<&'a str> {
    message
        .strip_prefix(prefix)?
        .split_once('`')
        .map(|(name, _)| name)
}

/// The names serde lists in backticks in `expected`.
fn backticked(expected: &str) -> Vec<&str> {
    expected.split('`').skip(1).step_by(2).collect()
}

/// The JSON type a Rust type description from serde stands for.
fn json_type(expected: &str) -> &'static str {
    const TYPES: [(&[&str], &str); 6] = [
        (
            &[
                "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128",
                "usize", "integer",
            ],
            "an integer",
        ),
        (&["f32", "f64", "float", "number"], "a number"),
        (&["bool", "boolean"], "true or false"),
        (&["string", "str", "char"], "a string"),
        (&["sequence", "array", "tuple", "Vec"], "an array"),
        (&["map", "struct", "object"], "an object"),
    ];
    let words: Vec<&str> = expected
        .split(|c: char| !c.is_ascii_alphanumeric())
        .collect();
    TYPES
        .into_iter()
        .find(|(names, _)| words.iter().any(|word| names.contains(word)))
        .map_or("the type the input schema gives", |(_, json)| json)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde::Deserialize;
    use serde_json::json;
    use sonarr_core::models::TagId;

    use super::{decode, undeclared_key};

    const SENTINEL: &str = "SENTINEL";

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    #[expect(dead_code, reason = "only decoding is under test")]
    struct Args {
        id: TagId,
        #[serde(default)]
        count: Option<u32>,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        flag: Option<bool>,
        #[serde(default)]
        pair: Option<(u8, u8)>,
        #[serde(default)]
        nested: Option<Vec<Nested>>,
        #[serde(default)]
        order: Option<Order>,
        #[serde(default)]
        map: Option<BTreeMap<String, u8>>,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    #[expect(dead_code, reason = "only decoding is under test")]
    struct Nested {
        label: String,
    }

    #[derive(Debug, Deserialize)]
    #[serde(rename_all = "lowercase")]
    enum Order {
        Asc,
        Desc,
    }

    fn refusal(arguments: serde_json::Value) -> String {
        decode::<Args>(arguments).unwrap_err()
    }

    #[test]
    fn each_refusal_names_the_path_in_its_own_words() {
        for (arguments, expected) in [
            (json!({}), "id: required"),
            (json!({"id": SENTINEL}), "id: must be an integer"),
            (json!({"id": 0}), "id: must be a positive integer"),
            (json!({"id": 1, "count": -1}), "count: out of range"),
            (
                json!({"id": 1, "name": [SENTINEL]}),
                "name: must be a string",
            ),
            (
                json!({"id": 1, "flag": SENTINEL}),
                "flag: must be true or false",
            ),
            (
                json!({"id": 1, "pair": [1, 2, 3]}),
                "pair: wrong number of items",
            ),
            (
                json!({"id": 1, "nested": SENTINEL}),
                "nested: must be an array",
            ),
            (
                json!({"id": 1, "nested": [SENTINEL]}),
                "nested[0]: must be an object",
            ),
            (
                json!({"id": 1, "nested": [{}]}),
                "nested[0].label: required",
            ),
            (
                json!({"id": 1, "nested": [{"label": "a", SENTINEL: 1}]}),
                "nested[0].SENTINEL: unknown key",
            ),
            (
                json!({"id": 1, "order": SENTINEL}),
                "order: must be one of asc, desc",
            ),
            (
                json!({"id": 1, "map": {"a": SENTINEL}}),
                "map.a: must be an integer",
            ),
            (json!(SENTINEL), "arguments: must be an object"),
        ] {
            assert_eq!(refusal(arguments.clone()), expected, "{arguments}");
        }
    }

    #[test]
    fn a_refusal_never_carries_serde_text_or_the_submitted_value() {
        for arguments in [
            json!({"id": SENTINEL}),
            json!({"id": 1, "order": SENTINEL}),
            json!({"id": 1, "count": -1}),
            json!({"id": 1, "nested": [{"label": SENTINEL, "x": SENTINEL}]}),
        ] {
            let text = refusal(arguments);
            for serde_text in [
                "SENTINEL\"",
                "`",
                "invalid type",
                "invalid value",
                "unknown variant",
                "unknown field",
                "missing field",
                "expected",
            ] {
                assert!(!text.contains(serde_text), "{text}");
            }
        }
    }

    #[test]
    fn an_unrecognized_refusal_points_at_the_schema() {
        #[derive(Debug, Deserialize)]
        #[expect(dead_code, reason = "only decoding is under test")]
        struct When {
            at: uuid::Uuid,
        }
        assert_eq!(
            decode::<When>(json!({"at": SENTINEL})).unwrap_err(),
            "at: not a valid value; see the input schema"
        );
    }

    #[test]
    fn an_undeclared_key_is_named_with_the_declared_ones() {
        let declared: Vec<Box<str>> = vec!["id".into(), "force".into()];
        assert_eq!(
            undeclared_key(&json!({"id": 1, "force": true}), &declared),
            None
        );
        assert_eq!(
            undeclared_key(&json!({"id": 1, "path": "/x"}), &declared).as_deref(),
            Some("invalid_arguments: unknown argument \"path\"; expected one of: id, force")
        );
        assert_eq!(
            undeclared_key(&json!({"path": "/x"}), &[]).as_deref(),
            Some("invalid_arguments: unknown argument \"path\"; this tool takes no arguments")
        );
    }
}
