//! A single matching condition within a custom format.

use crate::models;
use serde::{Deserialize, Serialize};

/// One condition a [`CustomFormatResource`](crate::models::CustomFormatResource)
/// evaluates against a release or media file.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomFormatSpecificationSchema {
    /// Sonarr's database id for the specification.
    pub id: Option<i32>,
    /// The specification's name.
    pub name: Option<String>,
    /// The specification implementation's type name.
    pub implementation: Option<String>,
    /// The implementation's display name.
    pub implementation_name: Option<String>,
    /// A link to more information about this specification.
    pub info_link: Option<String>,
    /// Invert the condition's result.
    pub negate: Option<bool>,
    /// Whether this condition must match for the custom format to apply.
    pub required: Option<bool>,
    /// Implementation-specific configuration fields.
    pub fields: Option<Vec<models::Field>>,
    /// Preset specifications users can choose from for this implementation.
    pub presets: Option<Vec<CustomFormatSpecificationSchema>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
