//! Auto tagging rules that assign tags to series matching a specification.

use crate::models;
use serde::{Deserialize, Serialize};

/// A rule that automatically applies tags to series matching its
/// specifications.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoTaggingResource {
    /// Sonarr's database id for the rule.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::AutoTaggingId>,
    /// The rule's name.
    pub name: Option<String>,
    /// Remove the tags again once a series stops matching the rule.
    pub remove_tags_automatically: Option<bool>,
    /// Ids of the tags applied to series matching this rule.
    pub tags: Option<Vec<models::TagId>>,
    /// The conditions a series must meet for this rule's tags to apply.
    pub specifications: Option<Vec<models::AutoTaggingSpecificationSchema>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
