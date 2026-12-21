//! Metadata to apply across a set of episode files at once.

use crate::models;
use serde::{Deserialize, Serialize};

/// Metadata to apply to a set of episode files, identified by
/// [`episode_file_ids`](Self::episode_file_ids).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeFileListResource {
    /// Ids of the episode files this metadata applies to.
    pub episode_file_ids: Option<Vec<models::EpisodeFileId>>,
    /// The files' languages.
    pub languages: Option<Vec<models::Language>>,
    /// The files' quality.
    pub quality: Option<models::QualityModel>,
    /// The scene release name the files came from.
    pub scene_name: Option<String>,
    /// The release group the files came from.
    pub release_group: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
