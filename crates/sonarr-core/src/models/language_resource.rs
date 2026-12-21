//! A language Sonarr can display or filter by.

use crate::models;
use serde::{Deserialize, Serialize};

/// A language Sonarr can display or filter by.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageResource {
    /// Sonarr's database id for the language.
    pub id: Option<i32>,
    /// The language's display name.
    pub name: Option<String>,
    /// The language's name in lowercase.
    pub name_lower: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
