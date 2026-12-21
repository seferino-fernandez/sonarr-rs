//! A release found by a search against an indexer, before it is grabbed.

use crate::models;
use serde::{Deserialize, Serialize};

/// A release Sonarr found on an indexer, with its parsed metadata and
/// approval status.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseResource {
    /// Sonarr's database id for the release.
    pub id: Option<i32>,
    /// The release's unique identifier from the indexer.
    pub guid: Option<String>,
    /// The release's quality and revision.
    pub quality: Option<models::QualityModel>,
    /// The release's quality weight, used to rank releases of the same
    /// quality.
    pub quality_weight: Option<i32>,
    /// The release's age, in days since it was published.
    pub age: Option<i32>,
    /// The release's age, in hours since it was published.
    pub age_hours: Option<f64>,
    /// The release's age, in minutes since it was published.
    pub age_minutes: Option<f64>,
    /// The release's size, in bytes.
    pub size: Option<i64>,
    /// Id of the indexer that returned this release.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub indexer_id: Option<models::IndexerId>,
    /// The indexer's display name.
    pub indexer: Option<String>,
    /// The release group parsed from the release title.
    pub release_group: Option<String>,
    /// The release sub-group parsed from the release title.
    pub sub_group: Option<String>,
    /// A hash identifying the release, parsed from its title.
    pub release_hash: Option<String>,
    /// The release's title, as reported by the indexer.
    pub title: Option<String>,
    /// Whether the release covers a full season.
    pub full_season: Option<bool>,
    /// Whether the release is scene-sourced.
    pub scene_source: Option<bool>,
    /// The season number parsed from the release.
    pub season_number: Option<i32>,
    /// The languages parsed from the release.
    pub languages: Option<Vec<models::Language>>,
    /// The release's language weight, used to rank releases of the same
    /// quality.
    pub language_weight: Option<i32>,
    /// The release's air date, as a calendar date.
    pub air_date: Option<String>,
    /// The series title parsed from the release.
    pub series_title: Option<String>,
    /// The episode numbers parsed from the release.
    pub episode_numbers: Option<Vec<i32>>,
    /// The absolute episode numbers parsed from the release.
    pub absolute_episode_numbers: Option<Vec<i32>>,
    /// The season number after scene mapping is applied.
    pub mapped_season_number: Option<i32>,
    /// The episode numbers after scene mapping is applied.
    pub mapped_episode_numbers: Option<Vec<i32>>,
    /// The absolute episode numbers after scene mapping is applied.
    pub mapped_absolute_episode_numbers: Option<Vec<i32>>,
    /// Id of the series this release maps to after scene mapping is applied.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub mapped_series_id: Option<models::SeriesId>,
    /// The episodes this release maps to after scene mapping is applied.
    pub mapped_episode_info: Option<Vec<models::ReleaseEpisodeResource>>,
    /// Whether the release passed all rejection checks.
    pub approved: Option<bool>,
    /// Whether the release was rejected for a reason that may clear on a
    /// later retry (e.g. a delay profile).
    pub temporarily_rejected: Option<bool>,
    /// Whether the release was rejected.
    pub rejected: Option<bool>,
    /// The series' TVDB id.
    pub tvdb_id: Option<i32>,
    /// The series' `TVRage` id.
    pub tv_rage_id: Option<i32>,
    /// The series' `IMDb` id.
    pub imdb_id: Option<String>,
    /// The reasons the release was rejected.
    pub rejections: Option<Vec<String>>,
    /// When the release was published.
    pub publish_date: Option<jiff::Timestamp>,
    /// A URL to the indexer's comment page for the release.
    pub comment_url: Option<String>,
    /// A URL to download the release.
    pub download_url: Option<String>,
    /// A URL to the indexer's info page for the release.
    pub info_url: Option<String>,
    /// Whether the release matches an episode Sonarr has requested.
    pub episode_requested: Option<bool>,
    /// Whether downloading the release is allowed.
    pub download_allowed: Option<bool>,
    /// The release's overall weight, used to rank competing releases.
    pub release_weight: Option<i32>,
    /// Custom formats that matched the release.
    pub custom_formats: Option<Vec<models::CustomFormatResource>>,
    /// The release's total custom format score.
    pub custom_format_score: Option<i32>,
    /// The scene name mapping applied to this release, if any.
    pub scene_mapping: Option<models::AlternateTitleResource>,
    /// The release's magnet URL, for torrent protocols.
    pub magnet_url: Option<String>,
    /// The release's torrent info hash.
    pub info_hash: Option<String>,
    /// The number of torrent seeders, if known.
    pub seeders: Option<i32>,
    /// The number of torrent leechers, if known.
    pub leechers: Option<i32>,
    /// The protocol used to download the release.
    pub protocol: Option<models::DownloadProtocol>,
    /// Bitmask of the indexer flags attached to this release.
    pub indexer_flags: Option<i32>,
    /// Whether the release is a daily episode release.
    pub is_daily: Option<bool>,
    /// Whether the release uses absolute episode numbering.
    pub is_absolute_numbering: Option<bool>,
    /// Whether the release might be a special episode.
    pub is_possible_special_episode: Option<bool>,
    /// Whether the release is a special episode.
    pub special: Option<bool>,
    /// Id of the series this release was searched for.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub series_id: Option<models::SeriesId>,
    /// Id of the episode this release was searched for.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub episode_id: Option<models::EpisodeId>,
    /// Ids of the episodes this release was searched for.
    pub episode_ids: Option<Vec<models::EpisodeId>>,
    /// Id of the download client this release was grabbed with, if any.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub download_client_id: Option<models::DownloadClientId>,
    /// Name of the download client this release was grabbed with, if any.
    pub download_client: Option<String>,
    /// Whether grabbing this release should override normal quality/rejection
    /// checks.
    pub should_override: Option<bool>,
    /// The season numbers parsed from the release.
    pub season_numbers: Option<Vec<i32>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
