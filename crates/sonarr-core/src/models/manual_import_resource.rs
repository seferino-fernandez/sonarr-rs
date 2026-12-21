//! A candidate file offered by manual import, with its parsed metadata.

use crate::models;
use serde::{Deserialize, Serialize};

/// A file Sonarr found during a manual import scan, along with the metadata
/// it parsed for it.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualImportResource {
    /// Sonarr's database id for the manual import candidate.
    pub id: Option<i32>,
    /// The file's full path on disk.
    pub path: Option<String>,
    /// The file's path relative to the root folder.
    pub relative_path: Option<String>,
    /// The name of the folder containing the file.
    pub folder_name: Option<String>,
    /// The file's name.
    pub name: Option<String>,
    /// The file's size, in bytes.
    pub size: Option<i64>,
    /// The series Sonarr matched the file to.
    pub series: Option<models::SeriesResource>,
    /// The season number Sonarr matched the file to.
    pub season_number: Option<i32>,
    /// The episodes Sonarr matched the file to.
    pub episodes: Option<Vec<models::EpisodeResource>>,
    /// Id of the episode file this import would replace, if any.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub episode_file_id: Option<models::EpisodeFileId>,
    /// The release group parsed from the file name.
    pub release_group: Option<String>,
    /// The file's quality.
    pub quality: Option<models::QualityModel>,
    /// The file's languages.
    pub languages: Option<Vec<models::Language>>,
    /// The quality's weight, used to compare qualities.
    pub quality_weight: Option<i32>,
    /// Id of the download client item the file came from, if any.
    pub download_id: Option<String>,
    /// Custom formats that matched the file.
    pub custom_formats: Option<Vec<models::CustomFormatResource>>,
    /// The file's total custom format score.
    pub custom_format_score: Option<i32>,
    /// Bitfield of indexer flags reported for the release the file came
    /// from.
    pub indexer_flags: Option<i32>,
    /// The type of release the file came from.
    pub release_type: Option<models::ReleaseType>,
    /// Reasons the file cannot be imported as-is, if any.
    pub rejections: Option<Vec<models::ImportRejectionResource>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
