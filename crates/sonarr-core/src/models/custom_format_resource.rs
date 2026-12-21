//! Named groups of specifications used to score releases.

use crate::models;
use serde::{Deserialize, Serialize};

/// A named group of specifications used to score releases and media files.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomFormatResource {
    /// Sonarr's database id for the custom format.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::CustomFormatId>,
    /// The custom format's name.
    pub name: Option<String>,
    /// Include this custom format's name when renaming files.
    pub include_custom_format_when_renaming: Option<bool>,
    /// The conditions a release or file must meet to match this custom format.
    pub specifications: Option<Vec<models::CustomFormatSpecificationSchema>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
