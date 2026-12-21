//! A series title parsed into its component parts.

use crate::models;
use serde::{Deserialize, Serialize};

/// A series title, parsed from a release or search term.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesTitleInfo {
    /// The parsed title, including the year if present.
    pub title: Option<String>,
    /// The parsed title with any year removed.
    pub title_without_year: Option<String>,
    /// The year parsed from the title, if any.
    pub year: Option<i32>,
    /// All title variants parsed from the input.
    pub all_titles: Option<Vec<String>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
