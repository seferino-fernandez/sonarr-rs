//! A request to set the monitored state for a set of episodes.

use crate::models;
use serde::{Deserialize, Serialize};

/// A request to set the monitored state for a set of episodes.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodesMonitoredResource {
    /// Ids of the episodes to update.
    pub episode_ids: Option<Vec<models::EpisodeId>>,
    /// Whether the episodes should be monitored.
    pub monitored: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
