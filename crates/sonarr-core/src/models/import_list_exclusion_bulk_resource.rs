//! A request to delete several import list exclusions at once.

use crate::models;
use serde::{Deserialize, Serialize};

/// A request to delete several import list exclusions at once.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportListExclusionBulkResource {
    /// Ids of the import list exclusions to delete.
    pub ids: Option<Vec<models::ImportListExclusionId>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
