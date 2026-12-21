//! Monitoring choices applied when a series is added.

use crate::models;
use serde::{Deserialize, Serialize};

/// Which episodes of a newly added series to monitor.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitoringOptions {
    /// Whether to leave episodes that already have files unmonitored.
    pub ignore_episodes_with_files: Option<bool>,
    /// Whether to leave episodes that do not have files unmonitored.
    pub ignore_episodes_without_files: Option<bool>,
    /// Which episodes to monitor.
    pub monitor: Option<models::MonitorTypes>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
