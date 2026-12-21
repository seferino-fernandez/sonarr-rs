//! The result of parsing a release title against the series library.

use crate::models;
use serde::{Deserialize, Serialize};

/// The result of parsing a release title, including the series and
/// episodes it was matched against.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseResource {
    /// Sonarr's database id for the parse result.
    pub id: Option<i32>,
    /// The release title that was parsed.
    pub title: Option<String>,
    /// The metadata parsed from the release title.
    pub parsed_episode_info: Option<models::ParsedEpisodeInfo>,
    /// The series the title was matched to.
    pub series: Option<models::SeriesResource>,
    /// The episodes the title was matched to.
    pub episodes: Option<Vec<models::EpisodeResource>>,
    /// The languages parsed from the release title.
    pub languages: Option<Vec<models::Language>>,
    /// Custom formats that matched the release title.
    pub custom_formats: Option<Vec<models::CustomFormatResource>>,
    /// The total custom format score for the release title.
    pub custom_format_score: Option<i32>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
