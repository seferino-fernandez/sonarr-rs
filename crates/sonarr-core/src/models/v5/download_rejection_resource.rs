//! One reason Sonarr rejected a release (Sonarr v5).

use crate::models;
use serde::{Deserialize, Serialize};

/// One reason Sonarr rejected a release, part of a
/// [`ReleaseDecisionResource`](crate::models::v5::ReleaseDecisionResource).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRejectionResource {
    /// A human-readable description of the rejection.
    pub message: Option<String>,
    /// The machine-readable reason for the rejection.
    pub reason: Option<models::v5::DownloadRejectionReason>,
    /// Whether the rejection is permanent or may clear on its own.
    pub r#type: Option<models::RejectionType>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
