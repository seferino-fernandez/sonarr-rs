//! Sonarr's decision on a release (Sonarr v5).

use crate::models;
use serde::{Deserialize, Serialize};

/// Sonarr's decision on a release, part of a v5
/// [`ReleaseResource`](crate::models::v5::ReleaseResource).
///
/// Sonarr derives the three flags from `rejections`: approved when there are none,
/// temporarily rejected when every one is temporary, and rejected when at
/// least one is permanent.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseDecisionResource {
    /// Whether the release passed all rejection checks.
    pub approved: Option<bool>,
    /// Whether every rejection of the release may clear on its own.
    pub temporarily_rejected: Option<bool>,
    /// Whether at least one rejection of the release is permanent.
    pub rejected: Option<bool>,
    /// Why the release was rejected, in Sonarr's order.
    pub rejections: Option<Vec<models::v5::DownloadRejectionResource>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
