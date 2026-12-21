//! Bulk deletion of blocklist entries.

use crate::models;
use serde::{Deserialize, Serialize};

/// The blocklist entries to delete in a bulk operation.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlocklistBulkResource {
    /// Ids of the blocklist entries to delete.
    pub ids: Option<Vec<models::BlocklistId>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
