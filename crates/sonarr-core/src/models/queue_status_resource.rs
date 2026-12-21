//! Aggregate counts summarizing the download queue's health.

use crate::models;
use serde::{Deserialize, Serialize};

/// Aggregate counts summarizing the state of the download queue.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueStatusResource {
    /// Sonarr's database id for the queue status snapshot.
    pub id: Option<i32>,
    /// The total number of items in the queue.
    pub total_count: Option<i32>,
    /// The number of items with errors or warnings.
    pub count: Option<i32>,
    /// The number of items with an unknown status.
    pub unknown_count: Option<i32>,
    /// Whether any queue item has an error.
    pub errors: Option<bool>,
    /// Whether any queue item has a warning.
    pub warnings: Option<bool>,
    /// Whether any queue item with an unknown status also has an error.
    pub unknown_errors: Option<bool>,
    /// Whether any queue item with an unknown status also has a warning.
    pub unknown_warnings: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
