//! Example file and folder names rendered from a naming config.

use crate::models;
use serde::{Deserialize, Serialize};

/// Example file and folder names rendered from a naming config, as returned by
/// `GET /api/v3/config/naming/examples`.
///
/// The spec declares no response schema for that endpoint, so this shape is
/// taken from upstream's `NamingExampleResource`
/// (`src/Sonarr.Api.V3/Config/NamingExampleResource.cs` @ `e84be49b`). Sonarr
/// sets an example to `null` when its format is invalid or blank.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NamingExampleResource {
    /// An example file name for a single standard episode.
    pub single_episode_example: Option<String>,
    /// An example file name for a multi-episode standard file.
    pub multi_episode_example: Option<String>,
    /// An example file name for a daily episode.
    pub daily_episode_example: Option<String>,
    /// An example file name for a single anime episode.
    pub anime_episode_example: Option<String>,
    /// An example file name for a multi-episode anime file.
    pub anime_multi_episode_example: Option<String>,
    /// An example series folder name.
    pub series_folder_example: Option<String>,
    /// An example season folder name.
    pub season_folder_example: Option<String>,
    /// An example specials folder name.
    pub specials_folder_example: Option<String>,
    /// Server fields this model doesn't type, kept so a GET → PUT round-trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
