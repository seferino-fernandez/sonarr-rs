//! Series and file counts for one quality profile (Sonarr v5).

use crate::models;
use serde::{Deserialize, Serialize};

/// Series and file statistics for one quality profile, part of a
/// [`StatisticsResource`](crate::models::StatisticsResource).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityProfileStatisticsResource {
    /// The quality profile's id.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub quality_profile_id: Option<models::QualityProfileId>,
    /// The quality profile's name.
    pub name: Option<String>,
    /// The number of series using the profile.
    pub series_count: Option<i32>,
    /// The number of episode files in those series.
    pub episode_file_count: Option<i32>,
    /// The total size of those episode files on disk, in bytes.
    pub size_on_disk: Option<i64>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
