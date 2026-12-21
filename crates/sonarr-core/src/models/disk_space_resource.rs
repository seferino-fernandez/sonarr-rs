//! Free and total space on disks Sonarr can see.

use crate::models;
use serde::{Deserialize, Serialize};

/// Free and total space on a disk visible to Sonarr.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskSpaceResource {
    /// Sonarr's database id for the disk entry.
    pub id: Option<i32>,
    /// The disk's mount path.
    pub path: Option<String>,
    /// The disk's display label.
    pub label: Option<String>,
    /// Free space on the disk, in bytes.
    pub free_space: Option<i64>,
    /// Total space on the disk, in bytes.
    pub total_space: Option<i64>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
