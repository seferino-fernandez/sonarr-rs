//! A release's proper/repack revision.

use crate::models;
use serde::{Deserialize, Serialize};

/// A release's version and whether it is a proper/repack.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Revision {
    /// The release's version number.
    pub version: Option<i32>,
    /// The real number, incremented for each proper/repack of the same
    /// version.
    pub real: Option<i32>,
    /// Whether this revision is a repack.
    pub is_repack: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
