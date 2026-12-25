//! File and episode counts for a whole series.

use crate::models;
use serde::{Deserialize, Serialize};

/// Episode and file statistics for a series.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesStatisticsResource {
    /// The number of seasons the series has.
    pub season_count: Option<i32>,
    /// The number of episodes across the series that have a file.
    pub episode_file_count: Option<i32>,
    /// The number of monitored episodes Sonarr expects for the series.
    pub episode_count: Option<i32>,
    /// The total number of episodes in the series, monitored or not.
    pub total_episode_count: Option<i32>,
    /// The total size of the series' files on disk, in bytes.
    pub size_on_disk: Option<i64>,
    /// The release groups the series' files were downloaded from.
    pub release_groups: Option<Vec<String>>,
    /// The percentage of the series' episodes that have a file.
    #[serde(serialize_with = "models::serialize_decimal")]
    pub percent_of_episodes: Option<f64>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
