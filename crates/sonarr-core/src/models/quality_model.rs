//! A release's quality together with its proper/repack revision.

use crate::models;
use serde::{Deserialize, Serialize};

/// A release's quality and its revision (proper/repack and version).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityModel {
    /// The release's quality.
    pub quality: Option<models::Quality>,
    /// The release's revision (proper/repack and version).
    pub revision: Option<models::Revision>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
