//! Views: how an operation's redacted output is projected for a table, a CSV
//! file or a compact MCP result.
//!
//! A view is data, never a renderer. It only ever receives the redacted JSON,
//! never the original typed result.

use serde_json::Value;

/// Presentation of already redacted data.
#[derive(Clone, Copy, Debug)]
pub enum View {
    /// One row per item of an array, or one row for any other value.
    Columns {
        /// Columns in output order.
        columns: &'static [Column],
    },
    /// One row per item of the array under `key` of a wrapping object, such as
    /// a paged response's `records`.
    Nested {
        /// Wire key of the wrapped array.
        key: &'static str,
        /// Columns in output order.
        columns: &'static [Column],
    },
    /// One object shown as a vertical field and value table.
    Fields {
        /// Columns, one per field, in output order.
        fields: &'static [Column],
    },
    /// A write's receipt: the operation, the affected ids and their count, and
    /// whether Sonarr queued the work.
    Receipt,
}

impl View {
    /// The columns this view shows; a receipt has none.
    #[must_use]
    pub const fn columns(&self) -> &'static [Column] {
        match self {
            Self::Columns { columns } | Self::Nested { columns, .. } => columns,
            Self::Fields { fields } => fields,
            Self::Receipt => &[],
        }
    }

    /// The rows this view shows for `value`.
    #[must_use]
    pub fn rows(&self, value: &Value) -> Vec<Vec<String>> {
        let row = |item: &Value| self.columns().iter().map(|c| c.cell(item)).collect();
        let items = match (self, value) {
            (Self::Receipt, _) => return Vec::new(),
            (Self::Nested { key, .. }, Value::Object(object)) => object.get(*key),
            _ => Some(value),
        };
        match items {
            Some(Value::Array(items)) => items.iter().map(row).collect(),
            Some(item) => vec![row(item)],
            None => Vec::new(),
        }
    }
}

/// One column: the wire key it reads, its label, and how its cell renders.
#[derive(Debug, Clone, Copy)]
pub struct Column {
    key: &'static str,
    label: &'static str,
    separator: Option<&'static str>,
}

impl Column {
    /// A column showing the value under `key` as a plain cell.
    #[must_use]
    pub const fn new(key: &'static str, label: &'static str) -> Self {
        Self {
            key,
            label,
            separator: None,
        }
    }

    /// A column joining the array under `key` with `separator`.
    #[must_use]
    pub const fn list(key: &'static str, label: &'static str, separator: &'static str) -> Self {
        Self {
            key,
            label,
            separator: Some(separator),
        }
    }

    /// The wire key the column reads.
    #[must_use]
    pub const fn key(&self) -> &'static str {
        self.key
    }

    /// The column label.
    #[must_use]
    pub const fn label(&self) -> &'static str {
        self.label
    }

    /// The cell this column shows for one item.
    #[must_use]
    pub fn cell(&self, item: &Value) -> String {
        let value = item.get(self.key);
        match (self.separator, value) {
            (Some(separator), Some(Value::Array(items))) => items
                .iter()
                .map(|element| value_cell(Some(element)))
                .collect::<Vec<_>>()
                .join(separator),
            _ => value_cell(value),
        }
    }
}

/// One cell: a scalar as text, an array or object as compact JSON, and a
/// missing or null value as empty.
#[must_use]
pub fn value_cell(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(value)) => value.clone(),
        Some(Value::Bool(value)) => value.to_string(),
        Some(Value::Number(value)) => value.to_string(),
        Some(value @ (Value::Array(_) | Value::Object(_))) => value.to_string(),
    }
}
