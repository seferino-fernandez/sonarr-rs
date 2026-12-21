//! Library-wide series, season, episode and file counts (Sonarr v5).

use crate::models;
use serde::{Deserialize, Serialize};

/// Library-wide statistics from `GET /api/v5/statistics`, over the series
/// that match the request's filters.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatisticsResource {
    /// The statistics record's id.
    pub id: Option<i32>,
    /// The number of series counted.
    pub series_count: Option<i32>,
    /// The number of monitored series.
    pub monitored_series_count: Option<i32>,
    /// The number of series whose episodes all have a file.
    pub completed_series_count: Option<i32>,
    /// The number of continuing series.
    pub continuing_series_count: Option<i32>,
    /// The number of ended series.
    pub ended_series_count: Option<i32>,
    /// The number of upcoming series, which have not aired yet.
    pub upcoming_series_count: Option<i32>,
    /// The number of series deleted upstream.
    pub deleted_series_count: Option<i32>,
    /// The number of standard series.
    pub standard_series_count: Option<i32>,
    /// The number of daily series.
    pub daily_series_count: Option<i32>,
    /// The number of anime series.
    pub anime_series_count: Option<i32>,
    /// The number of seasons across the counted series.
    pub season_count: Option<i32>,
    /// The number of seasons whose episodes all have a file.
    pub completed_season_count: Option<i32>,
    /// The total number of episodes, monitored or not.
    pub total_episode_count: Option<i32>,
    /// The number of monitored episodes.
    pub monitored_episode_count: Option<i32>,
    /// The number of episodes that have a file.
    pub downloaded_episode_count: Option<i32>,
    /// The number of aired, monitored episodes without a file.
    pub missing_episode_count: Option<i32>,
    /// The number of episodes that have not aired yet.
    pub unaired_episode_count: Option<i32>,
    /// The number of episode files.
    pub episode_file_count: Option<i32>,
    /// The total size of the episode files on disk, in bytes.
    pub size_on_disk: Option<i64>,
    /// Counts per quality profile.
    pub quality_profile_statistics: Option<Vec<models::QualityProfileStatisticsResource>>,
    /// Counts per file quality.
    pub quality_statistics: Option<Vec<models::QualityStatisticsResource>>,
    /// Counts per tag.
    pub tag_statistics: Option<Vec<models::TagStatisticsResource>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
