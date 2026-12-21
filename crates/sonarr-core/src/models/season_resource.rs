//! A single season of a series in the Sonarr library.

use crate::models;
use serde::{Deserialize, Serialize};

/// A season of a series, as tracked by Sonarr.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonResource {
    /// The season's number (0 for specials).
    pub season_number: Option<i32>,
    /// Whether the season is monitored for downloading.
    pub monitored: Option<bool>,
    /// File and episode statistics for the season.
    pub statistics: Option<models::SeasonStatisticsResource>,
    /// Cover images for the season.
    pub images: Option<Vec<models::MediaCover>>,
    /// The season's title.
    pub title: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
