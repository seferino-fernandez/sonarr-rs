//! Sonarr's file and folder naming settings.

use crate::models;
use serde::{Deserialize, Serialize};

/// Sonarr's naming settings for episode files and series/season folders.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NamingConfigResource {
    /// Sonarr's database id for the naming config.
    pub id: Option<i32>,
    /// Whether Sonarr renames episode files to match the naming format.
    pub rename_episodes: Option<bool>,
    /// Whether characters illegal in file names are replaced instead of
    /// removed.
    pub replace_illegal_characters: Option<bool>,
    /// Numeric code selecting how colons are replaced in file names.
    pub colon_replacement_format: Option<i32>,
    /// The custom replacement string used when
    /// [`colon_replacement_format`](Self::colon_replacement_format) selects a
    /// custom format.
    pub custom_colon_replacement_format: Option<String>,
    /// Numeric code selecting how multi-episode files are named.
    pub multi_episode_style: Option<i32>,
    /// The naming format applied to standard episodes.
    pub standard_episode_format: Option<String>,
    /// The naming format applied to daily episodes.
    pub daily_episode_format: Option<String>,
    /// The naming format applied to anime episodes.
    pub anime_episode_format: Option<String>,
    /// The naming format applied to series folders.
    pub series_folder_format: Option<String>,
    /// The naming format applied to season folders.
    pub season_folder_format: Option<String>,
    /// The naming format applied to specials folders.
    pub specials_folder_format: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
