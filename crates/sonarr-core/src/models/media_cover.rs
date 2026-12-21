//! A cover image URL for a series or episode.

use crate::models;
use serde::{Deserialize, Serialize};

/// A single cover image, with its local and remote URLs.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaCover {
    /// Which kind of cover image this is.
    pub cover_type: Option<models::MediaCoverTypes>,
    /// The image's URL as served by Sonarr.
    pub url: Option<String>,
    /// The image's original remote URL.
    pub remote_url: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
