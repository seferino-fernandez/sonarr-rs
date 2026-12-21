//! Cell helpers that turn optional field values into display strings.

/// Renders an optional string field as a display string, empty when absent.
pub(crate) fn flat(value: Option<&String>) -> String {
    value.cloned().unwrap_or_default()
}

/// Renders an `Option<T: Display>` (e.g. the generated `Option<i32>` /
/// `Option<bool>` fields) as a string, empty when `None`.
pub(crate) fn opt<T: std::fmt::Display>(value: Option<&T>) -> String {
    value.map_or_else(String::new, ToString::to_string)
}

/// The table-mode label for a boolean: `"Yes"` / `"No"`. The single source of
/// the literal, shared by [`flag`], the provider field card, the config card,
/// and the series detail card.
pub(crate) fn bool_label(b: bool) -> &'static str {
    if b { "Yes" } else { "No" }
}

/// Renders an `Option<bool>` for a list or field cell.
///
/// In table mode (`humanize == true`) emits `"Yes"` / `"No"`, with `None` an
/// empty string. Otherwise delegates to [`opt`] (`"true"` / `"false"` / `""`),
/// preserving the csv scripting contract byte-for-byte. Drop-in for `opt(b)`:
/// replace `opt(x.some_bool.as_ref())` with `flag(x.some_bool.as_ref(), humanize)`.
pub(crate) fn flag(value: Option<&bool>, humanize: bool) -> String {
    if humanize {
        value.map_or_else(String::new, |b| bool_label(*b).to_string())
    } else {
        opt(value)
    }
}

/// A JSON value as a detail-card cell, never as JSON: booleans read
/// `Yes`/`No`, arrays list their items, and objects list `key: value` pairs.
pub(crate) fn card_value(value: &serde_json::Value) -> String {
    display(value, bool_label)
}

/// A JSON value as a CSV cell, never as JSON: as [`card_value`], but
/// booleans read `true`/`false`.
pub(crate) fn csv_value(value: &serde_json::Value) -> String {
    display(value, |b| if b { "true" } else { "false" })
}

fn display(value: &serde_json::Value, boolean: fn(bool) -> &'static str) -> String {
    match value {
        serde_json::Value::Null => String::new(),
        serde_json::Value::Bool(b) => boolean(*b).to_owned(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(items) => items
            .iter()
            .map(|item| display(item, boolean))
            .collect::<Vec<_>>()
            .join(", "),
        serde_json::Value::Object(fields) => fields
            .iter()
            .map(|(key, field)| format!("{key}: {}", display(field, boolean)))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_values_are_never_json() {
        let value = serde_json::json!({
            "categories": [5030, 5040],
            "nested": {"enabled": true, "name": "x"},
            "none": null,
        });
        assert_eq!(
            card_value(&value),
            "categories: 5030, 5040, nested: enabled: Yes, name: x, none: "
        );
        assert_eq!(card_value(&serde_json::json!(false)), "No");
        assert_eq!(card_value(&serde_json::json!("text")), "text");
        assert_eq!(card_value(&serde_json::json!(1.5)), "1.5");
    }

    #[test]
    fn csv_values_are_never_json_and_keep_true_and_false() {
        let value = serde_json::json!({"tags": [1, 2], "nested": {"enabled": false}});
        assert_eq!(csv_value(&value), "nested: enabled: false, tags: 1, 2");
        assert_eq!(csv_value(&serde_json::json!(true)), "true");
        assert_eq!(csv_value(&serde_json::json!(null)), "");
    }

    #[test]
    fn opt_renders_value_and_empty() {
        assert_eq!(opt(Some(7).as_ref()), "7");
        assert_eq!(opt::<i32>(None), "");
    }

    #[test]
    fn bool_label_spelling() {
        assert_eq!(bool_label(true), "Yes");
        assert_eq!(bool_label(false), "No");
    }

    #[test]
    fn flag_humanized_yes_no() {
        assert_eq!(flag(Some(true).as_ref(), true), "Yes");
        assert_eq!(flag(Some(false).as_ref(), true), "No");
    }

    #[test]
    fn flag_raw_preserves_contract() {
        assert_eq!(flag(Some(true).as_ref(), false), "true");
        assert_eq!(flag(Some(false).as_ref(), false), "false");
    }

    #[test]
    fn flag_none_is_empty_both_modes() {
        assert_eq!(flag(None.as_ref(), true), "");
        assert_eq!(flag(None.as_ref(), false), "");
    }
}
