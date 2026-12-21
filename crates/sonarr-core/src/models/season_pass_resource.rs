//! A bulk monitoring update applied across many series' seasons.

use crate::models;
use serde::{Deserialize, Serialize};

/// A request to update monitoring for seasons across multiple series at
/// once.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonPassResource {
    /// The series and seasons to update.
    pub series: Option<Vec<models::SeasonPassSeriesResource>>,
    /// Which episodes of newly monitored seasons to monitor.
    pub monitoring_options: Option<models::MonitoringOptions>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
