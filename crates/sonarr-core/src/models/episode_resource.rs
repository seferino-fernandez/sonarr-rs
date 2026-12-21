//! Episodes of a series, as tracked by Sonarr.

use crate::models;
use serde::{Deserialize, Serialize};

/// An episode of a series in the Sonarr library.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeResource {
    /// Sonarr's database id for the episode.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::EpisodeId>,
    /// Id of the series the episode belongs to.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub series_id: Option<models::SeriesId>,
    /// The episode's TVDB id.
    pub tvdb_id: Option<i32>,
    /// Id of the episode's file, if it has one.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub episode_file_id: Option<models::EpisodeFileId>,
    /// The season number the episode belongs to.
    pub season_number: Option<i32>,
    /// The episode's number within its season.
    pub episode_number: Option<i32>,
    /// The episode's title.
    pub title: Option<String>,
    /// The episode's air date, as a calendar date.
    pub air_date: Option<String>,
    /// The episode's air date and time in UTC.
    pub air_date_utc: Option<jiff::Timestamp>,
    /// When Sonarr last searched for this episode.
    pub last_search_time: Option<jiff::Timestamp>,
    /// The episode's runtime, in minutes.
    pub runtime: Option<i32>,
    /// The type of season finale this episode is, if any.
    pub finale_type: Option<String>,
    /// The episode's synopsis.
    pub overview: Option<String>,
    /// The episode's file, if it has one.
    pub episode_file: Option<models::EpisodeFileResource>,
    /// Whether the episode has a file.
    pub has_file: Option<bool>,
    /// Whether the episode is monitored for downloading.
    pub monitored: Option<bool>,
    /// The episode's absolute episode number, spanning the whole series.
    pub absolute_episode_number: Option<i32>,
    /// The absolute episode number used in scene-released file names.
    pub scene_absolute_episode_number: Option<i32>,
    /// The episode number used in scene-released file names.
    pub scene_episode_number: Option<i32>,
    /// The season number used in scene-released file names.
    pub scene_season_number: Option<i32>,
    /// Whether the scene numbering for this episode has not been verified.
    pub unverified_scene_numbering: Option<bool>,
    /// When the episode finishes airing.
    pub end_time: Option<jiff::Timestamp>,
    /// When the episode's release becomes eligible to be grabbed.
    pub grab_date: Option<jiff::Timestamp>,
    /// The series the episode belongs to.
    pub series: Option<models::SeriesResource>,
    /// Cover images for the episode.
    pub images: Option<Vec<models::MediaCover>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
