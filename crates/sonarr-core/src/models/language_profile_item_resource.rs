//! A single language entry within a language profile.

use crate::models;
use serde::{Deserialize, Serialize};

/// A single language entry within a language profile.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageProfileItemResource {
    /// Sonarr's database id for the entry.
    pub id: Option<i32>,
    /// The language this entry represents.
    pub language: Option<models::Language>,
    /// Whether the language is allowed by this profile.
    pub allowed: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
