//! File counts for one quality (Sonarr v5).

use crate::models;
use serde::{Deserialize, Serialize};

/// Episode file statistics for one quality, part of a
/// [`StatisticsResource`](crate::models::StatisticsResource).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityStatisticsResource {
    /// The quality the files have.
    pub quality: Option<models::Quality>,
    /// The number of episode files with the quality.
    pub episode_file_count: Option<i32>,
    /// The total size of those episode files on disk, in bytes.
    pub size_on_disk: Option<i64>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
