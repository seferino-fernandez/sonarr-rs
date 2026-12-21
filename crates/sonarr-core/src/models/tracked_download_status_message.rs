//! A status message reported for a tracked download.

use crate::models;
use serde::{Deserialize, Serialize};

/// A grouped status message reported for a tracked download (e.g. per-file
/// warnings or errors).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackedDownloadStatusMessage {
    /// The message group's title (e.g. the affected file name).
    pub title: Option<String>,
    /// The individual messages in this group.
    pub messages: Option<Vec<String>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
