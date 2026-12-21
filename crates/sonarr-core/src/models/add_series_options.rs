//! Options controlling episode monitoring and search when adding a series.

use crate::models;
use serde::{Deserialize, Serialize};

/// Options applied when adding a new series to the library.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddSeriesOptions {
    /// Do not monitor episodes that already have files.
    pub ignore_episodes_with_files: Option<bool>,
    /// Do not monitor episodes that do not have files.
    pub ignore_episodes_without_files: Option<bool>,
    /// Which episodes to monitor after the series is added.
    pub monitor: Option<models::MonitorTypes>,
    /// Trigger a search for missing episodes after adding.
    pub search_for_missing_episodes: Option<bool>,
    /// Trigger a search for episodes below their quality cutoff after adding.
    pub search_for_cutoff_unmet_episodes: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
