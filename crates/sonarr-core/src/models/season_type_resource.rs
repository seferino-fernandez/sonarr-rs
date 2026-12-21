//! A season type available for a series.

use crate::models;
use serde::{Deserialize, Serialize};

/// A season type available for a series, with the season numbers and episode
/// count it covers.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonTypeResource {
    /// The season type's display name.
    pub name: Option<String>,
    /// The season type's identifier.
    pub r#type: Option<String>,
    /// The season numbers under this season type.
    pub season_numbers: Option<Vec<i32>>,
    /// The number of episodes under this season type.
    pub episode_count: Option<i32>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
