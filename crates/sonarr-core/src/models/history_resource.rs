//! A single Sonarr history event (grab, import, failure, and similar).

use crate::models;
use serde::{Deserialize, Serialize};

/// A single event in Sonarr's history (a grab, import, failure, or similar).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryResource {
    /// Sonarr's database id for the history event.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::HistoryId>,
    /// Id of the episode the event relates to.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub episode_id: Option<models::EpisodeId>,
    /// Id of the series the event relates to.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub series_id: Option<models::SeriesId>,
    /// The release's title.
    pub source_title: Option<String>,
    /// Languages the release was reported in.
    pub languages: Option<Vec<models::Language>>,
    /// The release's quality.
    pub quality: Option<models::QualityModel>,
    /// Custom formats that matched the release.
    pub custom_formats: Option<Vec<models::CustomFormatResource>>,
    /// The release's total custom format score.
    pub custom_format_score: Option<i32>,
    /// Whether the release did not meet the quality profile's cutoff.
    pub quality_cutoff_not_met: Option<bool>,
    /// When the event occurred.
    pub date: Option<jiff::Timestamp>,
    /// The download client's id for the download, if any.
    pub download_id: Option<String>,
    /// The kind of history event this record represents.
    pub event_type: Option<models::EpisodeHistoryEventType>,
    /// Additional event-type-specific data.
    pub data: Option<std::collections::BTreeMap<String, serde_json::Value>>,
    /// The episode the event relates to.
    pub episode: Option<models::EpisodeResource>,
    /// The series the event relates to.
    pub series: Option<models::SeriesResource>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
