//! A quality definition: its source and resolution.

use crate::models;
use serde::{Deserialize, Serialize};

/// A quality (e.g. WEBDL-1080p), identified by its source and resolution.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quality {
    /// Sonarr's database id for the quality.
    pub id: Option<i32>,
    /// The quality's display name.
    pub name: Option<String>,
    /// Where the quality's source media comes from.
    pub source: Option<models::QualitySource>,
    /// The quality's resolution, in pixels.
    pub resolution: Option<i32>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
