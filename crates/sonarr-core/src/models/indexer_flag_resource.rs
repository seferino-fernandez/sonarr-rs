//! A flag an indexer can attach to a release (for example freeleech).

use crate::models;
use serde::{Deserialize, Serialize};

/// A flag an indexer can attach to a release.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexerFlagResource {
    /// Sonarr's database id for the flag.
    pub id: Option<i32>,
    /// The flag's display name.
    pub name: Option<String>,
    /// The flag's name in lowercase.
    pub name_lower: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
