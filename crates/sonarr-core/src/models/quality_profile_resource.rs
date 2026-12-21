//! A quality profile: allowed qualities, upgrade behavior, and custom
//! format scoring.

use crate::models;
use serde::{Deserialize, Serialize};

/// A quality profile: which qualities are allowed, whether Sonarr upgrades
/// to better ones, and how custom format scores affect that.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityProfileResource {
    /// Sonarr's database id for the quality profile.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::QualityProfileId>,
    /// The profile's display name.
    pub name: Option<String>,
    /// Whether Sonarr upgrades files to a better quality once available.
    pub upgrade_allowed: Option<bool>,
    /// The quality (or group id) at which upgrading stops.
    pub cutoff: Option<i32>,
    /// The qualities and quality groups allowed by this profile, ordered from
    /// worst to best.
    pub items: Option<Vec<models::QualityProfileQualityItemResource>>,
    /// The minimum total custom format score a release must have to be
    /// grabbed.
    pub min_format_score: Option<i32>,
    /// The custom format score at which upgrading stops.
    pub cutoff_format_score: Option<i32>,
    /// The minimum custom format score improvement required to upgrade an
    /// existing file.
    pub min_upgrade_format_score: Option<i32>,
    /// The custom formats scored by this profile, and their scores.
    pub format_items: Option<Vec<models::ProfileFormatItemResource>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
