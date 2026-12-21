//! A named set of allowed languages and the cutoff Sonarr upgrades to.

use crate::models;
use serde::{Deserialize, Serialize};

/// A named set of allowed languages and the cutoff Sonarr upgrades releases
/// to.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageProfileResource {
    /// Sonarr's database id for the language profile.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::LanguageProfileId>,
    /// The profile's display name.
    pub name: Option<String>,
    /// Whether Sonarr upgrades episodes toward the cutoff language.
    pub upgrade_allowed: Option<bool>,
    /// The language Sonarr stops upgrading at.
    pub cutoff: Option<models::Language>,
    /// The languages allowed by this profile.
    pub languages: Option<Vec<models::LanguageProfileItemResource>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
