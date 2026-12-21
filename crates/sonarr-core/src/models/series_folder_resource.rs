//! A series folder for one language.

use crate::models;
use serde::{Deserialize, Serialize};

/// A folder holding a series' files for one language.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesFolderResource {
    /// The language this folder holds.
    pub language: Option<models::Language>,
    /// The folder's path.
    pub folder: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
