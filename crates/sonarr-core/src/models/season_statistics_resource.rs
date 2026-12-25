//! File and episode counts for a single season.

use crate::models;
use serde::{Deserialize, Serialize};

/// Episode and file statistics for a single season.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonStatisticsResource {
    /// When the season's next episode is due to air.
    pub next_airing: Option<jiff::Timestamp>,
    /// When the season's most recent episode aired.
    pub previous_airing: Option<jiff::Timestamp>,
    /// The number of episodes in the season that have a file.
    pub episode_file_count: Option<i32>,
    /// The number of monitored episodes Sonarr expects for the season.
    pub episode_count: Option<i32>,
    /// The total number of episodes in the season, monitored or not.
    pub total_episode_count: Option<i32>,
    /// The total size of the season's files on disk, in bytes.
    pub size_on_disk: Option<i64>,
    /// The release groups the season's files were downloaded from.
    pub release_groups: Option<Vec<String>>,
    /// The percentage of the season's episodes that have a file.
    #[serde(serialize_with = "models::serialize_decimal")]
    pub percent_of_episodes: Option<f64>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
