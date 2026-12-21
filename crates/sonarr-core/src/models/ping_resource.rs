//! The response body for Sonarr's health ping endpoint.

use crate::models;
use serde::{Deserialize, Serialize};

/// The response body for Sonarr's ping endpoint.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PingResource {
    /// The ping status.
    pub status: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
