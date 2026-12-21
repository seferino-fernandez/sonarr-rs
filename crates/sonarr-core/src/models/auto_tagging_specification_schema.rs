//! A single matching condition within an auto tagging rule.

use crate::models;
use serde::{Deserialize, Serialize};

/// One condition an [`AutoTaggingResource`](crate::models::AutoTaggingResource)
/// evaluates against a series.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoTaggingSpecificationSchema {
    /// Sonarr's database id for the specification.
    pub id: Option<i32>,
    /// The specification's name.
    pub name: Option<String>,
    /// The specification implementation's type name.
    pub implementation: Option<String>,
    /// The implementation's display name.
    pub implementation_name: Option<String>,
    /// Invert the condition's result.
    pub negate: Option<bool>,
    /// Whether this condition must match for the rule to apply.
    pub required: Option<bool>,
    /// Implementation-specific configuration fields.
    pub fields: Option<Vec<models::Field>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
