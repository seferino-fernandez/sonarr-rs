//! A root folder Sonarr can store series in.

use crate::models;
use serde::{Deserialize, Serialize};

/// A folder Sonarr uses as a root location for series storage.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RootFolderResource {
    /// Sonarr's database id for the root folder.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::RootFolderId>,
    /// The root folder's filesystem path.
    pub path: Option<String>,
    /// Whether the root folder is currently accessible.
    pub accessible: Option<bool>,
    /// Free space on the root folder's disk, in bytes.
    pub free_space: Option<i64>,
    /// Folders under this root folder that are not associated with any series.
    pub unmapped_folders: Option<Vec<models::UnmappedFolder>>,
    /// Total space on the root folder's drive, in bytes.
    pub total_space: Option<i64>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
