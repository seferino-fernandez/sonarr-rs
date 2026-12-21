//! A manual import candidate re-evaluated after a change (for example a
//! different quality or language selection).

use crate::models;
use serde::{Deserialize, Serialize};

/// A manual import candidate re-evaluated after a change.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualImportReprocessResource {
    /// An id identifying this manual import candidate.
    pub id: Option<i32>,
    /// The path to the file being imported.
    pub path: Option<String>,
    /// Id of the series the file is being imported for.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub series_id: Option<models::SeriesId>,
    /// The season number the file is being imported into.
    pub season_number: Option<i32>,
    /// The episodes the file is being imported for.
    pub episodes: Option<Vec<models::EpisodeResource>>,
    /// Ids of the episodes the file is being imported for.
    pub episode_ids: Option<Vec<models::EpisodeId>>,
    /// The quality selected for the import.
    pub quality: Option<models::QualityModel>,
    /// Languages selected for the import.
    pub languages: Option<Vec<models::Language>>,
    /// The release group selected for the import.
    pub release_group: Option<String>,
    /// The download client's id for the download, if any.
    pub download_id: Option<String>,
    /// Custom formats that matched the file.
    pub custom_formats: Option<Vec<models::CustomFormatResource>>,
    /// The file's total custom format score.
    pub custom_format_score: Option<i32>,
    /// The release's indexer flags, encoded as a bitmask.
    pub indexer_flags: Option<i32>,
    /// The release's type (season pack vs. single episode).
    pub release_type: Option<models::ReleaseType>,
    /// Why the candidate would be rejected, if it would be.
    pub rejections: Option<Vec<models::ImportRejectionResource>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
