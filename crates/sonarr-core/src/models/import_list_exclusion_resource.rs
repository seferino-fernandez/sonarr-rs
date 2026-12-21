//! A series excluded from being re-added by an import list.

use crate::models;
use serde::{Deserialize, Serialize};

/// A series Sonarr will not re-add even if an import list includes it.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportListExclusionResource {
    /// Sonarr's database id for the exclusion.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::ImportListExclusionId>,
    /// The excluded series' `TheTVDB` id.
    pub tvdb_id: Option<i32>,
    /// The excluded series' title.
    pub title: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
