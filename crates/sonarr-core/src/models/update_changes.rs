//! The changelog entries for a Sonarr update.

use crate::models;
use serde::{Deserialize, Serialize};

/// The new features and fixes included in a Sonarr update.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateChanges {
    /// New features and improvements in this update.
    pub new: Option<Vec<String>>,
    /// Bug fixes in this update.
    pub fixed: Option<Vec<String>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
