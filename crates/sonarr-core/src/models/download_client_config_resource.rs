//! Global download client settings.

use crate::models;
use serde::{Deserialize, Serialize};

/// Global settings shared by all download clients.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadClientConfigResource {
    /// Sonarr's database id for the config.
    pub id: Option<i32>,
    /// Folder name(s) treated as still-downloading working folders.
    pub download_client_working_folders: Option<String>,
    /// Watch download clients for completed downloads and import them.
    pub enable_completed_download_handling: Option<bool>,
    /// Automatically search for a replacement when a download fails.
    pub auto_redownload_failed: Option<bool>,
    /// Automatically search for a replacement when a download triggered by
    /// an interactive search fails.
    pub auto_redownload_failed_from_interactive_search: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
