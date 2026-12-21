//! The sort direction applied to a list query.

use super::wire_enum::wire_enum;

wire_enum! {
    request
    /// The sort direction applied to a list query.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum SortDirection {
        /// Use the endpoint's default sort direction.
        #[cfg_attr(feature = "clap", value(skip))]
        #[cfg_attr(feature = "schema", schemars(skip))]
        Default => "default",
        /// Sort in ascending order (alias: asc).
        #[cfg_attr(feature = "clap", value(alias = "asc"))]
        #[cfg_attr(feature = "schema", schemars(transform = sort_alias_schema))]
        Ascending => "ascending" | "asc",
        /// Sort in descending order (alias: desc).
        #[cfg_attr(feature = "clap", value(alias = "desc"))]
        #[cfg_attr(feature = "schema", schemars(transform = sort_alias_schema))]
        Descending => "descending" | "desc",
    }
}

// Schemars does not include serde aliases. Keep each variant closed while
// advertising the short spelling accepted by both front ends.
#[cfg(feature = "schema")]
fn sort_alias_schema(schema: &mut schemars::Schema) {
    let alias = match schema.get("const").and_then(serde_json::Value::as_str) {
        Some("ascending") => "asc",
        Some("descending") => "desc",
        _ => return,
    };
    if let Some(value) = schema.remove("const") {
        schema.insert("enum".into(), serde_json::json!([value, alias]));
    }
}

#[cfg(test)]
mod tests {
    use super::SortDirection;

    #[test]
    fn aliases_serialize_as_canonical_wire_names() {
        for (input, expected, wire) in [
            ("asc", SortDirection::Ascending, "ascending"),
            ("ascending", SortDirection::Ascending, "ascending"),
            ("desc", SortDirection::Descending, "descending"),
            ("descending", SortDirection::Descending, "descending"),
        ] {
            let parsed: SortDirection = serde_json::from_value(serde_json::json!(input)).unwrap();
            assert_eq!(parsed, expected);
            assert_eq!(serde_json::to_value(parsed).unwrap(), wire);
        }
    }

    #[test]
    fn default_round_trips_and_unknown_values_are_rejected() {
        let parsed: SortDirection = serde_json::from_value(serde_json::json!("default")).unwrap();
        assert_eq!(serde_json::to_value(parsed).unwrap(), "default");
        serde_json::from_value::<SortDirection>(serde_json::json!("someFutureValue")).unwrap_err();
    }
}
