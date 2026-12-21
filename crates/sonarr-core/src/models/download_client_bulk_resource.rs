//! Bulk edits applied to multiple download clients at once.

use crate::models;
use serde::{Deserialize, Serialize};

/// The download clients and settings to update in a bulk edit.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadClientBulkResource {
    /// Ids of the download clients to edit.
    pub ids: Option<Vec<models::DownloadClientId>>,
    /// Tag ids to apply, per [`apply_tags`](Self::apply_tags).
    pub tags: Option<Vec<models::TagId>>,
    /// How [`tags`](Self::tags) is merged with each client's existing tags.
    pub apply_tags: Option<models::ApplyTags>,
    /// Enable or disable the download clients.
    pub enable: Option<bool>,
    /// The new priority for the download clients.
    pub priority: Option<i32>,
    /// Remove completed downloads from the client after import.
    pub remove_completed_downloads: Option<bool>,
    /// Remove failed downloads from the client.
    pub remove_failed_downloads: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
