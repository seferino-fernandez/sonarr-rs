//! The API root's report of which API versions Sonarr serves.

use crate::models;
use serde::{Deserialize, Serialize};

/// The API versions Sonarr serves, as reported by `GET /api`.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiInfoResource {
    /// The current API version, such as `v3`.
    pub current: Option<String>,
    /// API versions that are still served but deprecated.
    pub deprecated: Option<Vec<String>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
