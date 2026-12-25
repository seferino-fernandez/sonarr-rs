//! A single item in Sonarr's download queue.

use crate::models;
use serde::{Deserialize, Serialize};

/// A download in progress (or pending) in Sonarr's queue.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueResource {
    /// Sonarr's database id for the queue item.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::QueueItemId>,
    /// Id of the series the download is for.
    pub series_id: Option<models::LinkedId<models::SeriesId>>,
    /// Id of the episode the download is for.
    pub episode_id: Option<models::LinkedId<models::EpisodeId>>,
    /// The season number the download is for.
    pub season_number: Option<i32>,
    /// The series the download is for.
    pub series: Option<models::SeriesResource>,
    /// The episode the download is for.
    pub episode: Option<models::EpisodeResource>,
    /// The download's languages.
    pub languages: Option<Vec<models::Language>>,
    /// The download's quality.
    pub quality: Option<models::QualityModel>,
    /// Custom formats that matched the download.
    pub custom_formats: Option<Vec<models::CustomFormatResource>>,
    /// The download's total custom format score.
    pub custom_format_score: Option<i32>,
    /// The download's total size, in bytes.
    #[serde(serialize_with = "models::serialize_decimal")]
    pub size: Option<f64>,
    /// The download's title.
    pub title: Option<String>,
    /// When the download is estimated to finish.
    pub estimated_completion_time: Option<jiff::Timestamp>,
    /// When the download was added to the queue.
    pub added: Option<jiff::Timestamp>,
    /// The download's current status.
    pub status: Option<models::QueueStatus>,
    /// The download's tracked status, as reported by the download client.
    pub tracked_download_status: Option<models::TrackedDownloadStatus>,
    /// The download's tracked state, as reported by the download client.
    pub tracked_download_state: Option<models::TrackedDownloadState>,
    /// Status messages reported for the download.
    pub status_messages: Option<Vec<models::TrackedDownloadStatusMessage>>,
    /// A description of the error, if the download failed.
    pub error_message: Option<String>,
    /// The download client's id for this download.
    pub download_id: Option<String>,
    /// The download's protocol.
    pub protocol: Option<models::DownloadProtocol>,
    /// The download client handling this download.
    pub download_client: Option<String>,
    /// Whether the download client has a post-import category configured
    /// for this download.
    pub download_client_has_post_import_category: Option<bool>,
    /// The indexer the download came from.
    pub indexer: Option<String>,
    /// The download's output path, once complete.
    pub output_path: Option<String>,
    /// Whether the episode already has a file on disk.
    pub episode_has_file: Option<bool>,
    /// The number of bytes still left to download.
    #[serde(serialize_with = "models::serialize_decimal")]
    pub sizeleft: Option<f64>,
    /// How much time remains, as reported by the download client.
    pub timeleft: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
