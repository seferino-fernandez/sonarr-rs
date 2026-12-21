//! Backup archives Sonarr has created.

use crate::models;
use serde::{Deserialize, Serialize};

/// A backup archive of Sonarr's database and configuration.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupResource {
    /// Sonarr's database id for the backup.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::BackupId>,
    /// The backup file's name.
    pub name: Option<String>,
    /// The backup file's path.
    pub path: Option<String>,
    /// How the backup was created.
    pub r#type: Option<models::BackupType>,
    /// The backup file's size, in bytes.
    pub size: Option<i64>,
    /// When the backup was created.
    pub time: Option<jiff::Timestamp>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
