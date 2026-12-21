//! Releases Sonarr has blocklisted so they are not grabbed again.

use crate::models;
use serde::{Deserialize, Serialize};

/// A release blocklisted so Sonarr will not grab it again.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlocklistResource {
    /// Sonarr's database id for the blocklist entry.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::BlocklistId>,
    /// Id of the series the blocklisted release was for.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub series_id: Option<models::SeriesId>,
    /// Ids of the episodes the blocklisted release was for.
    pub episode_ids: Option<Vec<models::EpisodeId>>,
    /// The release's title.
    pub source_title: Option<String>,
    /// Languages the release was reported in.
    pub languages: Option<Vec<models::Language>>,
    /// The release's quality.
    pub quality: Option<models::QualityModel>,
    /// Custom formats that matched the release.
    pub custom_formats: Option<Vec<models::CustomFormatResource>>,
    /// When the release was blocklisted.
    pub date: Option<jiff::Timestamp>,
    /// The release's download protocol.
    pub protocol: Option<models::DownloadProtocol>,
    /// The indexer the release came from.
    pub indexer: Option<String>,
    /// Why the release was blocklisted.
    pub message: Option<String>,
    /// The series the blocklisted release was for.
    pub series: Option<models::SeriesResource>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
