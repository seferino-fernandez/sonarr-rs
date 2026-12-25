//! A quality's file size limits and sort weight.

use crate::models;
use serde::{Deserialize, Serialize};

/// A quality's allowed file size range and its weight in the quality
/// ordering.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityDefinitionResource {
    /// Sonarr's database id for the quality definition.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::QualityDefinitionId>,
    /// The quality this definition configures.
    pub quality: Option<models::Quality>,
    /// The quality definition's display title.
    pub title: Option<String>,
    /// The quality's weight, used to order qualities from worst to best.
    pub weight: Option<i32>,
    /// The minimum file size allowed for this quality.
    #[serde(serialize_with = "models::serialize_decimal")]
    pub min_size: Option<f64>,
    /// The maximum file size allowed for this quality.
    #[serde(serialize_with = "models::serialize_decimal")]
    pub max_size: Option<f64>,
    /// The preferred file size for this quality.
    #[serde(serialize_with = "models::serialize_decimal")]
    pub preferred_size: Option<f64>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
