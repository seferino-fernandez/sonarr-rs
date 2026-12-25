//! A vote count and average rating (e.g. from TVDB).

use crate::models;
use serde::{Deserialize, Serialize};

/// A vote count and average rating for a series or episode.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ratings {
    /// The number of votes the rating is based on.
    pub votes: Option<i32>,
    /// The average rating value.
    #[serde(serialize_with = "models::serialize_rating")]
    pub value: Option<f64>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
