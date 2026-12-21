//! A series' title and overview in one language.

use crate::models;
use serde::{Deserialize, Serialize};

/// A series' title and overview translated into one language.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesTranslationResource {
    /// The translation's language.
    pub language: Option<models::Language>,
    /// The series' title in this language.
    pub title: Option<String>,
    /// The series' overview in this language.
    pub overview: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
