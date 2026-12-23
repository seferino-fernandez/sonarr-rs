//! Shared rendering helpers for provider resources of every kind.
//!
//! Every provider kind renders the same shapes: a summary row per
//! provider, a `name = value` field listing (with secrets already redacted by
//! core before this layer sees them), and a case-insensitive schema-template
//! filter by implementation name.

use sonarr_core::client::providers::ProviderTestAllResult;
use sonarr_core::client::providers::ProviderTestResult;
use sonarr_core::models::Field;

use crate::output::{self, OutputFormat};

/// Renders a provider's fields as `name = value` lines.
///
/// Secret values must already be redacted by the caller before this is
/// called; this function does not mask anything.
pub(crate) fn render_fields(fields: &[Field]) -> String {
    fields
        .iter()
        .map(|f| {
            let name = f.name.as_deref().unwrap_or_default();
            let value = f.value.as_ref().map_or_else(String::new, render_value);
            format!("{name} = {value}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Renders a single JSON field value as a compact display string (unquoted for
/// strings, `Display` for scalars, compact JSON for arrays/objects).
fn render_value(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => String::new(),
        other @ (serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::Array(_)
        | serde_json::Value::Object(_)) => other.to_string(),
    }
}

/// Renders a provider's `fields[]` as ordered `(label, value)` pairs for a
/// `DetailView` field group: the label falls back to the machine name; the unit
/// is appended when present; fields are sorted by `Field.order` (orderless
/// fields last); fields with an empty value, or with neither name nor label,
/// are skipped.
///
/// Secret values must already be redacted by the caller before this is called.
pub(crate) fn field_lines(fields: &[Field]) -> Vec<(String, String)> {
    let mut indexed: Vec<(i32, String, String)> = fields
        .iter()
        .filter_map(|f| {
            let key = field_key(f);
            if key.is_empty() {
                return None;
            }
            let value = field_value(f);
            if value.is_empty() {
                return None;
            }
            Some((f.order.unwrap_or(i32::MAX), key, value))
        })
        .collect();
    indexed.sort_by_key(|(order, _, _)| *order);
    indexed
        .into_iter()
        .map(|(_, key, value)| (key, value))
        .collect()
}

/// The display key for a field: its `label`, falling back to its machine `name`.
fn field_key(f: &Field) -> String {
    let label = output::flat(f.label.as_ref());
    if label.is_empty() {
        output::flat(f.name.as_ref())
    } else {
        label
    }
}

/// The display value for a field: the rendered JSON value with the unit appended
/// when both are present. Empty when the value is null/absent.
fn field_value(f: &Field) -> String {
    let value = f
        .value
        .as_ref()
        .map_or_else(String::new, output::card_value);
    if value.is_empty() {
        return String::new();
    }
    let unit = output::flat(f.unit.as_ref());
    if unit.is_empty() {
        value
    } else {
        format!("{value} {unit}")
    }
}

/// Returns the index of the schema template whose `implementation` matches
/// `wanted` case-insensitively, if any.
///
/// `implementations` is the list of each template's implementation name
/// (already extracted from the resources). Used by `schema --implementation`.
pub(crate) fn find_implementation(implementations: &[String], wanted: &str) -> Option<usize> {
    implementations
        .iter()
        .position(|impl_name| impl_name.eq_ignore_ascii_case(wanted))
}

/// Prints a single provider test result in `output` format. Shared by every
/// provider command module (the result type is provider-agnostic).
///
/// - Table: `valid`, or `invalid:` followed by one indented
///   `propertyName: errorMessage [severity]` line per validation failure (the
///   ` [severity]` suffix is omitted when the severity is empty).
/// - JSON: `{"isValid", "validationFailures": [{"propertyName",
///   "errorMessage", "severity", "isWarning"}]}`, the MCP server's shape.
/// - CSV: headers `Valid`, `Property Name`, `Error Message`, one row per
///   failure; a result with no failures is one row with empty failure cells.
pub(crate) fn render_test(
    result: &ProviderTestResult,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(result, output, None, out)
}

/// The CSV rows [`render_test`] prints.
fn result_csv_rows(result: &ProviderTestResult) -> Vec<Vec<String>> {
    let valid = result.is_valid.to_string();
    if result.validation_failures.is_empty() {
        return vec![vec![valid, String::new(), String::new()]];
    }
    result
        .validation_failures
        .iter()
        .map(|failure| {
            vec![
                valid.clone(),
                failure.property_name.clone(),
                failure.error_message.clone(),
            ]
        })
        .collect()
}

/// Builds the lines [`render_test`] prints.
fn result_lines(result: &ProviderTestResult) -> Vec<String> {
    if result.is_valid {
        return vec!["valid".to_string()];
    }
    let mut lines = vec!["invalid:".to_string()];
    lines.extend(result.validation_failures.iter().map(|failure| {
        let line = format!("  {}: {}", failure.property_name, failure.error_message);
        if failure.severity.is_empty() {
            line
        } else {
            format!("{line} [{}]", failure.severity)
        }
    }));
    lines
}

/// Prints a test-all sweep in `output` format. Shared by every provider command
/// module.
///
/// - Table and CSV: headers `ID`, `Name`, `Valid`, `Failures` (the failure
///   count), one row per provider; `Valid` reads `Yes`/`No` in the table and
///   raw `true`/`false` in CSV.
/// - JSON: an array of `{"id", "isValid", "name", "validationFailures"}`, the
///   core [`ProviderTestAllResult`] serialization the MCP server also returns.
pub(crate) fn render_test_all<Id: std::fmt::Display + serde::Serialize>(
    results: &[ProviderTestAllResult<Id>],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(results, output, None, out)
}

/// The table/CSV rows [`render_test_all`] prints; table mode renders `Valid` as
/// `Yes`/`No`, CSV as `true`/`false`.
fn all_result_rows<Id: std::fmt::Display>(
    results: &[ProviderTestAllResult<Id>],
    mode: OutputFormat,
) -> Vec<Vec<String>> {
    results
        .iter()
        .map(|r| {
            vec![
                r.id.to_string(),
                r.name.clone(),
                output::flag(Some(r.is_valid).as_ref(), mode.is_table()),
                r.validation_failures.len().to_string(),
            ]
        })
        .collect()
}

impl output::Render for ProviderTestResult {
    type Data = Self;
    fn data(&self) -> &Self {
        self
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        ["Valid", "Property Name", "Error Message"]
            .into_iter()
            .map(Into::into)
            .collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        result_csv_rows(self)
    }
    fn detail(&self, _color: bool) -> crate::error::Result<Option<String>> {
        Ok(Some(
            output::visible(&result_lines(self).join("\n")).into_owned(),
        ))
    }
}
impl<Id: std::fmt::Display + serde::Serialize> output::Render for [ProviderTestAllResult<Id>] {
    type Data = Self;
    fn data(&self) -> &Self {
        self
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        ["ID", "Name", "Valid", "Failures"]
            .into_iter()
            .map(Into::into)
            .collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        all_result_rows(self, mode)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        all_result_rows, field_lines, find_implementation, render_fields, result_csv_rows,
        result_lines,
    };
    use sonarr_core::client::providers::ProviderTestAllResult;
    use sonarr_core::client::providers::ProviderTestResult;
    use sonarr_core::client::providers::ProviderValidationFailure;
    use sonarr_core::models::Field;

    fn host_failure() -> ProviderValidationFailure {
        ProviderValidationFailure {
            property_name: "host".to_string(),
            error_message: "Unable to connect".to_string(),
            severity: "error".to_string(),
            is_warning: false,
        }
    }

    #[test]
    fn a_test_result_as_json_matches_the_mcp_shape() {
        let result = ProviderTestResult {
            is_valid: false,
            validation_failures: vec![host_failure()],
        };
        assert_eq!(
            serde_json::to_value(&result).unwrap(),
            serde_json::json!({
                "isValid": false,
                "validationFailures": [{
                    "propertyName": "host",
                    "errorMessage": "Unable to connect",
                    "severity": "error",
                    "isWarning": false,
                }],
            })
        );
    }

    #[test]
    fn a_test_result_as_csv_has_one_row_per_failure_or_one_valid_row() {
        let invalid = ProviderTestResult {
            is_valid: false,
            validation_failures: vec![host_failure()],
        };
        assert_eq!(
            result_csv_rows(&invalid),
            vec![vec!["false", "host", "Unable to connect"]]
        );
        let valid = ProviderTestResult {
            is_valid: true,
            validation_failures: Vec::new(),
        };
        assert_eq!(result_csv_rows(&valid), vec![vec!["true", "", ""]]);
    }

    #[test]
    fn a_test_all_result_as_json_matches_the_mcp_shape() {
        let results = vec![ProviderTestAllResult {
            id: 2,
            name: "qBittorrent".to_string(),
            is_valid: false,
            validation_failures: vec![host_failure()],
        }];
        assert_eq!(
            serde_json::to_value(&results).unwrap(),
            serde_json::json!([{
                "id": 2,
                "name": "qBittorrent",
                "isValid": false,
                "validationFailures": [{
                    "propertyName": "host",
                    "errorMessage": "Unable to connect",
                    "severity": "error",
                    "isWarning": false,
                }],
            }])
        );
    }

    #[test]
    fn a_test_all_result_humanizes_valid_in_tables_only() {
        let results = vec![ProviderTestAllResult {
            id: 1,
            name: "SABnzbd".to_string(),
            is_valid: true,
            validation_failures: Vec::new(),
        }];
        assert_eq!(
            all_result_rows(&results, crate::output::OutputFormat::Table),
            vec![vec!["1", "SABnzbd", "Yes", "0"]]
        );
        assert_eq!(
            all_result_rows(&results, crate::output::OutputFormat::Csv),
            vec![vec!["1", "SABnzbd", "true", "0"]]
        );
    }

    #[test]
    fn a_test_result_shows_each_failure_severity() {
        let result = ProviderTestResult {
            is_valid: false,
            validation_failures: vec![
                ProviderValidationFailure {
                    property_name: "host".to_string(),
                    error_message: "Unable to connect".to_string(),
                    severity: "error".to_string(),
                    is_warning: false,
                },
                ProviderValidationFailure {
                    property_name: "tvCategory".to_string(),
                    error_message: "Category does not exist".to_string(),
                    severity: "warning".to_string(),
                    is_warning: true,
                },
                ProviderValidationFailure {
                    property_name: "apiKey".to_string(),
                    error_message: "Invalid API Key".to_string(),
                    severity: String::new(),
                    is_warning: false,
                },
            ],
        };
        assert_eq!(
            result_lines(&result),
            vec![
                "invalid:",
                "  host: Unable to connect [error]",
                "  tvCategory: Category does not exist [warning]",
                "  apiKey: Invalid API Key",
            ]
        );
    }

    #[test]
    fn a_passing_test_result_reports_valid() {
        let result = ProviderTestResult {
            is_valid: true,
            validation_failures: Vec::new(),
        };
        assert_eq!(result_lines(&result), vec!["valid"]);
    }

    #[test]
    fn renders_name_value_pairs() {
        let fields = vec![Field {
            name: Some("host".to_string()),
            value: Some(serde_json::json!("localhost")),
            ..Field::default()
        }];
        assert_eq!(render_fields(&fields), "host = localhost");
    }

    #[test]
    fn implementation_match_is_case_insensitive() {
        let impls = vec!["Newznab".to_string(), "Torznab".to_string()];
        assert_eq!(find_implementation(&impls, "newznab"), Some(0));
        assert_eq!(find_implementation(&impls, "TORZNAB"), Some(1));
        assert_eq!(find_implementation(&impls, "missing"), None);
    }

    #[test]
    fn field_lines_orders_by_order_and_uses_label() {
        let fields = vec![
            Field {
                order: Some(2),
                name: Some("apiKey".to_string()),
                label: Some("API Key".to_string()),
                value: Some(serde_json::json!("secret")),
                ..Field::default()
            },
            Field {
                order: Some(1),
                name: Some("apiUrl".to_string()),
                label: Some("API URL".to_string()),
                value: Some(serde_json::json!("https://x")),
                ..Field::default()
            },
        ];
        let lines = field_lines(&fields);
        assert_eq!(
            lines,
            vec![
                ("API URL".to_string(), "https://x".to_string()),
                ("API Key".to_string(), "secret".to_string()),
            ]
        );
    }

    #[test]
    fn field_lines_falls_back_to_name_and_appends_unit() {
        let fields = vec![Field {
            order: Some(1),
            name: Some("retention".to_string()),
            label: Some(String::new()),
            unit: Some("days".to_string()),
            value: Some(serde_json::json!(1500)),
            ..Field::default()
        }];
        let lines = field_lines(&fields);
        assert_eq!(
            lines,
            vec![("retention".to_string(), "1500 days".to_string())]
        );
    }

    #[test]
    fn field_lines_skips_empty_values_and_keyless_fields() {
        let fields = vec![
            Field {
                order: Some(1),
                name: Some("host".to_string()),
                value: None,
                ..Field::default()
            },
            Field {
                order: Some(2),
                value: Some(serde_json::json!("orphan")),
                ..Field::default()
            },
        ];
        assert_eq!(field_lines(&fields), [] as [(String, String); 0]);
    }

    #[test]
    fn field_lines_places_orderless_fields_last() {
        let fields = vec![
            Field {
                name: Some("zzz".to_string()),
                value: Some(serde_json::json!("a")),
                ..Field::default()
            },
            Field {
                order: Some(0),
                name: Some("aaa".to_string()),
                value: Some(serde_json::json!("b")),
                ..Field::default()
            },
        ];
        let lines = field_lines(&fields);
        assert_eq!(lines[0].0, "aaa");
        assert_eq!(lines[1].0, "zzz");
    }

    #[test]
    fn field_lines_renders_bool_as_yes_no() {
        let fields = vec![Field {
            order: Some(1),
            name: Some("removeCompletedDownloads".to_string()),
            value: Some(serde_json::json!(true)),
            ..Field::default()
        }];
        assert_eq!(
            field_lines(&fields),
            vec![("removeCompletedDownloads".to_string(), "Yes".to_string())]
        );
    }

    #[test]
    fn render_fields_keeps_raw_bool_for_csv_contract() {
        let fields = vec![Field {
            name: Some("enabled".to_string()),
            value: Some(serde_json::json!(false)),
            ..Field::default()
        }];
        assert_eq!(render_fields(&fields), "enabled = false");
    }
}
