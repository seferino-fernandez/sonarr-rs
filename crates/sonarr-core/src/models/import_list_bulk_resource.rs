//! A request to bulk-edit several import lists at once.

use crate::models;
use serde::{Deserialize, Serialize};

/// A request to bulk-edit several import lists at once.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportListBulkResource {
    /// Ids of the import lists to update.
    pub ids: Option<Vec<models::ImportListId>>,
    /// Tag ids to apply.
    pub tags: Option<Vec<models::TagId>>,
    /// How [`tags`](Self::tags) are merged with each import list's existing
    /// tags.
    pub apply_tags: Option<models::ApplyTags>,
    /// Whether series found by the import list are added automatically.
    pub enable_automatic_add: Option<bool>,
    /// The root folder new series are added under.
    pub root_folder_path: Option<String>,
    /// The quality profile assigned to new series.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub quality_profile_id: Option<models::QualityProfileId>,
    /// How each import list's tags are applied to series already in the
    /// library.
    pub tag_existing: Option<models::TagExistingType>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
