//! When a release was last grabbed or failed (Sonarr v5).

use crate::models;
use serde::{Deserialize, Serialize};

/// A release's grab and failure history, part of a v5
/// [`ReleaseResource`](crate::models::v5::ReleaseResource).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseHistoryResource {
    /// When the release was last grabbed.
    pub grabbed: Option<jiff::Timestamp>,
    /// When the release last failed.
    pub failed: Option<jiff::Timestamp>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
