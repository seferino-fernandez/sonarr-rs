//! Sonarr-wide indexer settings.

use crate::models;
use serde::{Deserialize, Serialize};

/// Sonarr-wide settings applied to all indexers.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexerConfigResource {
    /// Sonarr's database id for the indexer config.
    pub id: Option<i32>,
    /// The minimum age, in minutes, a Usenet release must be before it is
    /// grabbed.
    pub minimum_age: Option<i32>,
    /// How long releases are retained, in days.
    pub retention: Option<i32>,
    /// The maximum release size, in megabytes.
    pub maximum_size: Option<i32>,
    /// How often RSS feeds are synced, in minutes.
    pub rss_sync_interval: Option<i32>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
