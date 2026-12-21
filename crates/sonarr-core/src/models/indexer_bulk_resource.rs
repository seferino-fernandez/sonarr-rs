//! A request to bulk-edit several indexers at once.

use crate::models;
use serde::{Deserialize, Serialize};

/// A request to bulk-edit several indexers at once.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexerBulkResource {
    /// Ids of the indexers to update.
    pub ids: Option<Vec<models::IndexerId>>,
    /// Tag ids to apply.
    pub tags: Option<Vec<models::TagId>>,
    /// How [`tags`](Self::tags) are merged with each indexer's existing
    /// tags.
    pub apply_tags: Option<models::ApplyTags>,
    /// Whether RSS sync is enabled.
    pub enable_rss: Option<bool>,
    /// Whether automatic search is enabled.
    pub enable_automatic_search: Option<bool>,
    /// Whether interactive search is enabled.
    pub enable_interactive_search: Option<bool>,
    /// The indexer's search priority.
    pub priority: Option<i32>,
    /// The maximum age, in days, a single episode release may be for a season
    /// search to still include it.
    pub season_search_maximum_single_episode_age: Option<i32>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
