//! Episode metadata parsed from a release title.

use crate::models;
use serde::{Deserialize, Serialize};

/// Metadata Sonarr parsed out of a release title (series, season, episode
/// numbers, quality, and similar).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedEpisodeInfo {
    /// The raw release title that was parsed.
    pub release_title: Option<String>,
    /// The series title parsed from the release.
    pub series_title: Option<String>,
    /// Additional detail on the parsed series title.
    pub series_title_info: Option<models::SeriesTitleInfo>,
    /// The quality parsed from the release.
    pub quality: Option<models::QualityModel>,
    /// The season number parsed from the release.
    pub season_number: Option<i32>,
    /// The episode numbers parsed from the release.
    pub episode_numbers: Option<Vec<i32>>,
    /// The absolute episode numbers parsed from the release.
    pub absolute_episode_numbers: Option<Vec<i32>>,
    /// The special episode's absolute numbers parsed from the release.
    #[serde(serialize_with = "models::serialize_decimals")]
    pub special_absolute_episode_numbers: Option<Vec<f64>>,
    /// The air date parsed from the release.
    pub air_date: Option<String>,
    /// The languages parsed from the release.
    pub languages: Option<Vec<models::Language>>,
    /// Whether the release covers a full season.
    pub full_season: Option<bool>,
    /// Whether the release covers only part of a season.
    pub is_partial_season: Option<bool>,
    /// Whether the release covers multiple seasons.
    pub is_multi_season: Option<bool>,
    /// Whether the release is a season extra.
    pub is_season_extra: Option<bool>,
    /// Whether the release is one part of an episode split across multiple
    /// files.
    pub is_split_episode: Option<bool>,
    /// Whether the release belongs to a mini-series.
    pub is_mini_series: Option<bool>,
    /// Whether the release is a special episode.
    pub special: Option<bool>,
    /// The release group parsed from the release.
    pub release_group: Option<String>,
    /// The release hash parsed from the release.
    pub release_hash: Option<String>,
    /// The season part number parsed from the release, for seasons split
    /// across multiple releases.
    pub season_part: Option<i32>,
    /// The raw tokens the release title was parsed into.
    pub release_tokens: Option<String>,
    /// The daily episode's part number, for daily episodes split across
    /// multiple releases.
    pub daily_part: Option<i32>,
    /// Whether the release is a daily episode.
    pub is_daily: Option<bool>,
    /// Whether the release uses absolute episode numbering.
    pub is_absolute_numbering: Option<bool>,
    /// Whether the release might be a special episode.
    pub is_possible_special_episode: Option<bool>,
    /// Whether the release might use scene-style season numbering for a
    /// special.
    pub is_possible_scene_season_special: Option<bool>,
    /// The type of release this is.
    pub release_type: Option<models::ReleaseType>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
