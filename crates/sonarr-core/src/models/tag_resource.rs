//! A tag Sonarr can apply to series and other entities.

use crate::models;
use serde::{Deserialize, Serialize};

/// A tag that can be attached to series, indexers, and other entities.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagResource {
    /// Sonarr's database id for the tag.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::TagId>,
    /// The tag's label.
    pub label: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
