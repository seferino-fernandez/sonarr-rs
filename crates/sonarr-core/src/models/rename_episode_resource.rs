//! A preview of the file rename Sonarr would apply to an episode.

use crate::models;
use serde::{Deserialize, Serialize};

/// A preview of the rename Sonarr would apply to an episode's file.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameEpisodeResource {
    /// Sonarr's database id for the episode file.
    pub id: Option<i32>,
    /// Id of the series the episode belongs to.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub series_id: Option<models::SeriesId>,
    /// The season number the episode belongs to.
    pub season_number: Option<i32>,
    /// The episode numbers covered by the file.
    pub episode_numbers: Option<Vec<i32>>,
    /// Id of the episode file that would be renamed.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub episode_file_id: Option<models::EpisodeFileId>,
    /// The file's current path.
    pub existing_path: Option<String>,
    /// The path the file would be renamed to.
    pub new_path: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
