//! A quality (or group of qualities) within a quality profile.

use crate::models;
use serde::{Deserialize, Serialize};

/// A single entry in a quality profile: either one allowed quality, or a
/// named group of qualities treated as equivalent.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityProfileQualityItemResource {
    /// Sonarr's database id for the entry.
    pub id: Option<i32>,
    /// The group's display name, when this entry is a group.
    pub name: Option<String>,
    /// The quality this entry represents, when it is not a group.
    pub quality: Option<models::Quality>,
    /// The qualities belonging to this group, when this entry is a group.
    pub items: Option<Vec<QualityProfileQualityItemResource>>,
    /// Whether this quality (or group) is allowed by the profile.
    pub allowed: Option<bool>,
    /// The minimum release size allowed for this quality.
    #[serde(serialize_with = "models::serialize_decimal")]
    pub min_size: Option<f64>,
    /// The maximum release size allowed for this quality.
    #[serde(serialize_with = "models::serialize_decimal")]
    pub max_size: Option<f64>,
    /// The preferred release size for this quality.
    #[serde(serialize_with = "models::serialize_decimal")]
    pub preferred_size: Option<f64>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
