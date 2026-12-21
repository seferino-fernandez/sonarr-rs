//! Saved filters for Sonarr UI list views.

use crate::models;
use serde::{Deserialize, Serialize};

/// A saved filter for a Sonarr UI list view.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomFilterResource {
    /// Sonarr's database id for the filter.
    pub id: Option<i32>,
    /// Which list view this filter applies to.
    pub r#type: Option<String>,
    /// The filter's display name.
    pub label: Option<String>,
    /// The filter's conditions, as an opaque list of key/value maps.
    pub filters: Option<Vec<std::collections::BTreeMap<String, serde_json::Value>>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
