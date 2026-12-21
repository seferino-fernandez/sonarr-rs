//! Bulk edits applied to multiple custom formats at once.

use crate::models;
use serde::{Deserialize, Serialize};

/// The custom formats and setting to update in a bulk edit.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomFormatBulkResource {
    /// Ids of the custom formats to edit.
    pub ids: Option<Vec<models::CustomFormatId>>,
    /// Include the custom format name when renaming files.
    pub include_custom_format_when_renaming: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
