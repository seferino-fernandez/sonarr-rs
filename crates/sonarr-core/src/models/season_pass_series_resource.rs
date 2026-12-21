//! One series' monitoring update within a season pass request.

use crate::models;
use serde::{Deserialize, Serialize};

/// A series and the seasons whose monitoring should be updated.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonPassSeriesResource {
    /// Sonarr's database id for the series.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::SeriesId>,
    /// Whether the series itself should be monitored.
    pub monitored: Option<bool>,
    /// The seasons whose monitoring should be updated.
    pub seasons: Option<Vec<models::SeasonResource>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
