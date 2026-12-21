//! A custom format entry within a quality profile, with its score.

use crate::models;
use serde::{Deserialize, Serialize};

/// A custom format's score within a quality profile.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileFormatItemResource {
    /// Sonarr's database id for the profile format entry.
    pub id: Option<i32>,
    /// Id of the custom format this entry scores.
    pub format: Option<i32>,
    /// The custom format's display name.
    pub name: Option<String>,
    /// The score this custom format contributes within the profile.
    pub score: Option<i32>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
