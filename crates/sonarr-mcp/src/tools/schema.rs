//! Tool schemas: input schemas generated from the argument types and closed,
//! so they advertise that unexpected properties are not accepted, and output
//! schemas generated for serialization from the result types.
//!
//! Closing a schema only changes what is advertised; nothing here validates
//! arguments. The call pipeline rejects unknown top-level keys and decodes the
//! arguments before confirmation; every argument type also denies unknown
//! fields.
//!
//! Output schemas stay open: a compact summary's schema also describes the
//! whole record a `verbose` call returns.

use rmcp::model::JsonObject;
use schemars::JsonSchema;
use schemars::generate::SchemaSettings;
use serde_json::{Map, Value};

/// The input schema of a tool with arguments `A`, as they deserialize.
pub(super) fn input_schema<A: JsonSchema>() -> JsonObject {
    root_schema::<A>(SchemaSettings::draft2020_12())
}

/// The output schema of a tool returning `R`, as it serializes.
pub(super) fn output_schema<R: JsonSchema>() -> JsonObject {
    root_schema::<R>(SchemaSettings::draft2020_12().for_serialize())
}

/// The root schema of `T` under `settings`, without the type's own title
/// and description, which describe a Rust type rather than the tool.
fn root_schema<T: JsonSchema>(settings: SchemaSettings) -> JsonObject {
    let schema = settings.into_generator().into_root_schema_for::<T>();
    let mut object = match schema.to_value() {
        Value::Object(object) => object,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Map::new()
        }
    };
    object.remove("title");
    object.remove("description");
    object
        .entry("type")
        .or_insert_with(|| Value::String("object".to_owned()));
    object
}

/// Recursively sets `additionalProperties: false` on every object schema node
/// within a JSON Schema value: the root, nested `properties`, `items`, and any
/// `$defs`/`definitions`. Idempotent.
pub(super) fn close_object_schemas(schema: &mut Value) {
    match schema {
        Value::Object(map) => {
            close_object_map(map);
        }
        Value::Array(items) => {
            for item in items {
                close_object_schemas(item);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// Closes a single object schema map in place: for every object schema node it
/// sets `additionalProperties: false` and `required: []` when those keys are
/// absent, then recurses into nested values. Idempotent.
///
/// The empty `required: []` truthfully declares "no fields are required" for
/// parameterless/all-optional tools (schemars omits the key entirely when a
/// struct has no mandatory fields), satisfying scanners that require an explicit
/// `required` declaration. An existing `required` array is preserved verbatim.
pub(super) fn close_object_map(map: &mut Map<String, Value>) {
    let is_object_schema =
        map.get("type").and_then(Value::as_str) == Some("object") || map.contains_key("properties");
    if is_object_schema {
        if !map.contains_key("additionalProperties") {
            map.insert("additionalProperties".to_string(), Value::Bool(false));
        }
        if !map.contains_key("required") {
            map.insert("required".to_string(), Value::Array(Vec::new()));
        }
    }
    for (_key, value) in map.iter_mut() {
        close_object_schemas(value);
    }
}

#[cfg(test)]
mod tests {
    use super::close_object_schemas;
    use serde_json::json;

    #[test]
    fn closes_top_level_object() {
        let mut schema = json!({"type": "object", "properties": {"a": {"type": "string"}}});
        close_object_schemas(&mut schema);
        assert_eq!(schema["additionalProperties"], json!(false));
        assert_eq!(schema["required"], json!([]));
    }

    #[test]
    fn closes_nested_object_and_defs() {
        let mut schema = json!({
            "type": "object",
            "properties": {
                "items": {
                    "type": "array",
                    "items": {"type": "object", "properties": {"x": {"type": "number"}}}
                }
            },
            "$defs": {"Inner": {"type": "object", "properties": {"y": {"type": "string"}}}}
        });
        close_object_schemas(&mut schema);
        assert_eq!(schema["additionalProperties"], json!(false));
        assert_eq!(schema["required"], json!([]));
        assert_eq!(
            schema["properties"]["items"]["items"]["additionalProperties"],
            json!(false)
        );
        assert_eq!(
            schema["properties"]["items"]["items"]["required"],
            json!([])
        );
        assert_eq!(
            schema["$defs"]["Inner"]["additionalProperties"],
            json!(false)
        );
        assert_eq!(schema["$defs"]["Inner"]["required"], json!([]));
    }

    #[test]
    fn closes_empty_no_arg_object() {
        let mut schema = json!({"type": "object", "properties": {}});
        close_object_schemas(&mut schema);
        assert_eq!(schema["additionalProperties"], json!(false));
        assert_eq!(schema["required"], json!([]));
    }

    #[test]
    fn inserts_empty_required_when_absent() {
        // An object schema with no `required` key gets an explicit `required: []`.
        let mut schema = json!({"type": "object", "properties": {"a": {"type": "string"}}});
        assert!(schema.get("required").is_none());
        close_object_schemas(&mut schema);
        assert_eq!(schema["required"], json!([]));
    }

    #[test]
    fn preserves_existing_non_empty_required() {
        // A populated `required` (e.g. from schemars for a mandatory field) must
        // be preserved verbatim, never overwritten or emptied.
        let mut schema = json!({
            "type": "object",
            "properties": {"id": {"type": "string"}},
            "required": ["id"]
        });
        close_object_schemas(&mut schema);
        assert_eq!(schema["required"], json!(["id"]));
        assert_eq!(schema["additionalProperties"], json!(false));
    }

    #[test]
    fn preserves_existing_additional_properties() {
        let mut schema = json!({"type": "object", "additionalProperties": true});
        close_object_schemas(&mut schema);
        assert_eq!(schema["additionalProperties"], json!(true));
    }
}

#[cfg(test)]
mod tool_tests {
    use rmcp::ServerHandler;
    use rmcp::model::ProtocolVersion;
    use serde_json::Value;

    use crate::tools::handler::AppTools;
    use crate::tools::test_support::client;

    /// The largest input schema a tool may advertise.
    const MAX_INPUT_SCHEMA_BYTES: usize = 4096;
    /// The largest output schema a tool may advertise.
    const MAX_OUTPUT_SCHEMA_BYTES: usize = 8192;

    fn tools() -> AppTools {
        AppTools::new(client(), crate::config::McpConfig::default())
    }

    fn input(tools: &AppTools, name: &str) -> Value {
        let entry = tools
            .get(name)
            .unwrap_or_else(|| panic!("missing tool {name}"));
        Value::Object((*entry.tool.input_schema).clone())
    }

    #[test]
    fn every_input_schema_is_closed_and_declares_required() {
        for tool in tools().list(false) {
            let schema = Value::Object((*tool.input_schema).clone());
            assert_eq!(schema["additionalProperties"], false, "{}", tool.name);
            assert!(schema["required"].is_array(), "{}", tool.name);
        }
    }

    #[test]
    fn every_schema_fits_its_size_cap() {
        for tool in tools().list(false) {
            let input = serde_json::to_vec(&*tool.input_schema).unwrap().len();
            assert!(
                input <= MAX_INPUT_SCHEMA_BYTES,
                "{} input is {input} bytes",
                tool.name
            );
            let output = tool.output_schema.as_ref().expect("an output schema");
            let output = serde_json::to_vec(&**output).unwrap().len();
            assert!(
                output <= MAX_OUTPUT_SCHEMA_BYTES,
                "{} output is {output} bytes",
                tool.name
            );
        }
    }

    #[test]
    fn output_schemas_stay_open_for_whole_records() {
        for tool in tools().list(false) {
            let output = tool.output_schema.as_ref().expect("an output schema");
            assert_ne!(
                output.get("additionalProperties"),
                Some(&Value::Bool(false)),
                "{}",
                tool.name
            );
        }
    }

    #[test]
    fn embedding_flags_default_to_on() {
        let tools = tools();
        for (name, flags) in [
            ("sonarr_list_queue", ["include_series", "include_episode"]),
            ("sonarr_list_history", ["include_series", "include_episode"]),
        ] {
            let schema = input(&tools, name);
            for flag in flags {
                assert_eq!(schema["properties"][flag]["default"], true, "{name}.{flag}");
            }
        }
        let calendar = input(&tools, "sonarr_list_calendar");
        assert_eq!(calendar["properties"]["include_series"]["default"], true);
    }

    #[test]
    fn paged_tools_bound_the_page_size() {
        let tools = tools();
        for name in [
            "sonarr_list_series",
            "sonarr_list_queue",
            "sonarr_list_history",
            "sonarr_list_blocklist",
            "sonarr_list_wanted_missing",
            "sonarr_list_wanted_cutoff",
            "sonarr_list_exclusions",
            "sonarr_list_logs",
        ] {
            let schema = input(&tools, name);
            let size = &schema["properties"]["page_size"];
            assert_eq!(size["maximum"], 100, "{name}");
            assert_eq!(size["default"], 25, "{name}");
            assert_eq!(schema["properties"]["page"]["minimum"], 1, "{name}");
        }
    }

    #[test]
    fn merged_tools_advertise_their_keys_as_closed_sets() {
        let tools = tools();
        let values = |name: &str, key: &str| -> Vec<Value> {
            let schema = input(&tools, name);
            let property = &schema["properties"][key];
            let variants = property["oneOf"]
                .as_array()
                .or_else(|| property["enum"].as_array())
                .unwrap_or_else(|| panic!("{name}.{key} is a closed set: {property}"));
            variants
                .iter()
                .map(|variant| {
                    variant
                        .get("const")
                        .cloned()
                        .unwrap_or_else(|| variant.clone())
                })
                .collect()
        };
        assert_eq!(
            values("sonarr_list_providers", "kind"),
            [
                "indexer",
                "download_client",
                "import_list",
                "notification",
                "metadata"
            ]
        );
        assert_eq!(
            values("sonarr_bulk_delete_providers", "kind"),
            ["indexer", "download_client", "import_list"]
        );
        assert_eq!(
            values("sonarr_get_settings", "section"),
            [
                "naming",
                "media_management",
                "indexer",
                "download_client",
                "import_list"
            ]
        );
        assert_eq!(values("sonarr_get_log_file", "source"), ["app", "update"]);
    }

    #[test]
    fn naming_examples_declare_every_naming_field() {
        let schema = input(&tools(), "sonarr_get_naming_examples");
        let properties = schema["properties"].as_object().unwrap();
        for field in [
            "id",
            "rename_episodes",
            "replace_illegal_characters",
            "colon_replacement_format",
            "custom_colon_replacement_format",
            "multi_episode_style",
            "standard_episode_format",
            "daily_episode_format",
            "anime_episode_format",
            "series_folder_format",
            "season_folder_format",
            "specials_folder_format",
            "resource_name",
        ] {
            assert!(properties.contains_key(field), "{field}");
        }
    }

    /// The server names its protocol version instead of following
    /// `ProtocolVersion::LATEST`, so an SDK bump cannot change it.
    #[test]
    fn advertises_current_protocol_version() {
        assert_eq!(
            tools().get_info().protocol_version,
            ProtocolVersion::V_2026_07_28
        );
    }

    /// `Implementation::default()` and `from_build_env()` both expand `env!`
    /// inside rmcp, so they would report the SDK's name and version.
    #[test]
    fn identifies_itself_rather_than_the_sdk() {
        let server_info = tools().get_info().server_info;
        assert_eq!(server_info.name, env!("CARGO_PKG_NAME"));
        assert_eq!(server_info.version, env!("CARGO_PKG_VERSION"));
    }
}
