//! A path mapping between a remote download client and Sonarr's local
//! filesystem.

use crate::models;
use serde::{Deserialize, Serialize};

/// A mapping from a remote download client's path to a local path Sonarr can
/// access.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemotePathMappingResource {
    /// Sonarr's database id for the mapping.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::RemotePathMappingId>,
    /// The download client's host.
    pub host: Option<String>,
    /// The path as reported by the remote download client.
    pub remote_path: Option<String>,
    /// The equivalent local path Sonarr should use instead.
    pub local_path: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
