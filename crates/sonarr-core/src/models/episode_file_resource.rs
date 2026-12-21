//! Episode files as tracked by Sonarr on disk.

use crate::models;
use serde::{Deserialize, Serialize};

/// An episode's media file on disk, as tracked by Sonarr.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeFileResource {
    /// Sonarr's database id for the file.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::EpisodeFileId>,
    /// Id of the series the file belongs to.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub series_id: Option<models::SeriesId>,
    /// The season number the file belongs to.
    pub season_number: Option<i32>,
    /// The file's path relative to the series folder.
    pub relative_path: Option<String>,
    /// The file's full path on disk.
    pub path: Option<String>,
    /// The file's size, in bytes.
    pub size: Option<i64>,
    /// When the file was added to Sonarr.
    pub date_added: Option<jiff::Timestamp>,
    /// The scene release name the file came from.
    pub scene_name: Option<String>,
    /// The release group the file came from.
    pub release_group: Option<String>,
    /// The file's languages.
    pub languages: Option<Vec<models::Language>>,
    /// The file's quality.
    pub quality: Option<models::QualityModel>,
    /// Custom formats that match the file.
    pub custom_formats: Option<Vec<models::CustomFormatResource>>,
    /// The file's total custom format score.
    pub custom_format_score: Option<i32>,
    /// Bitfield of indexer flags reported for the release the file came from.
    pub indexer_flags: Option<i32>,
    /// The type of release the file came from.
    pub release_type: Option<models::ReleaseType>,
    /// Technical details extracted from the media file (codecs, streams,
    /// etc.).
    pub media_info: Option<models::MediaInfoResource>,
    /// Whether the file is below its quality profile's cutoff.
    pub quality_cutoff_not_met: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
