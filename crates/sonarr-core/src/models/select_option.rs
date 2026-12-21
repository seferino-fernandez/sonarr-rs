//! A single choice in a select-list form field.

use crate::models;
use serde::{Deserialize, Serialize};

/// One choice available in a [`Field`](crate::models::Field) that renders as
/// a select list.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectOption {
    /// The choice's underlying value.
    pub value: Option<i32>,
    /// The choice's display name.
    pub name: Option<String>,
    /// The choice's display order within the select list.
    pub order: Option<i32>,
    /// Additional hint text shown alongside the choice.
    pub hint: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
