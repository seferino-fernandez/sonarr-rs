//! Sonarr-wide import list sync settings.

use crate::models;
use serde::{Deserialize, Serialize};

/// Sonarr-wide settings controlling how import lists are synced.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportListConfigResource {
    /// Sonarr's database id for the import list config.
    pub id: Option<i32>,
    /// What Sonarr does with series that are removed from an import list.
    pub list_sync_level: Option<models::ListSyncLevelType>,
    /// The tag applied to series added or kept by list sync.
    pub list_sync_tag: Option<i32>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
