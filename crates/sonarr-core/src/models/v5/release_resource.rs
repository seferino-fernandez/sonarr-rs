//! A release found by a search, with Sonarr's decision on it (Sonarr v5).

use crate::models;
use serde::{Deserialize, Serialize};

/// A release Sonarr found on an indexer, nested as v5 serves it.
///
/// It holds what the indexer reported (`release`), what Sonarr parsed from it
/// (`parsed_info`), Sonarr's decision on it with typed rejection reasons
/// (`decision`) and its grab history (`history`).
///
/// Shares its name with the v3 [`ReleaseResource`](crate::models::ReleaseResource),
/// whose flat shape `release_search` returns.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseResource {
    /// Sonarr's database id for the release.
    pub id: Option<i32>,
    /// What Sonarr parsed from the release's title. v5's `seasonNumbers` is
    /// kept in its `extra`.
    pub parsed_info: Option<models::ParsedEpisodeInfo>,
    /// What the indexer reported about the release.
    pub release: Option<models::v5::ReleaseInfoResource>,
    /// Sonarr's decision on the release, with any rejection reasons.
    pub decision: Option<models::v5::ReleaseDecisionResource>,
    /// When the release was last grabbed or failed.
    pub history: Option<models::v5::ReleaseHistoryResource>,
    /// The release's quality weight, used to rank releases of the same quality.
    pub quality_weight: Option<i32>,
    /// The languages parsed from the release.
    pub languages: Option<Vec<models::Language>>,
    /// The season number after scene mapping is applied.
    pub mapped_season_number: Option<i32>,
    /// The episode numbers after scene mapping is applied.
    pub mapped_episode_numbers: Option<Vec<i32>>,
    /// The absolute episode numbers after scene mapping is applied.
    pub mapped_absolute_episode_numbers: Option<Vec<i32>>,
    /// Id of the series the release was mapped to.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub mapped_series_id: Option<models::SeriesId>,
    /// The episodes the release was mapped to.
    pub mapped_episode_info: Option<Vec<models::ReleaseEpisodeResource>>,
    /// Whether the release matches an episode Sonarr has requested.
    pub episode_requested: Option<bool>,
    /// Whether downloading the release is allowed.
    pub download_allowed: Option<bool>,
    /// The release's overall weight, used to rank competing releases.
    pub release_weight: Option<i32>,
    /// The custom formats the release matches.
    pub custom_formats: Option<Vec<models::CustomFormatResource>>,
    /// The release's total custom format score.
    pub custom_format_score: Option<i32>,
    /// The scene name mapping applied to this release, if any.
    pub scene_mapping: Option<models::AlternateTitleResource>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
