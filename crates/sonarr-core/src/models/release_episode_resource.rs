//! Episode info attached to a release search result.

use crate::models;
use serde::{Deserialize, Serialize};

/// An episode matched to a release returned by a release search.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseEpisodeResource {
    /// Sonarr's database id for the episode.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::EpisodeId>,
    /// The season number the episode belongs to.
    pub season_number: Option<i32>,
    /// The episode's number within its season.
    pub episode_number: Option<i32>,
    /// The episode's absolute episode number, spanning the whole series.
    pub absolute_episode_number: Option<i32>,
    /// The episode's title.
    pub title: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
