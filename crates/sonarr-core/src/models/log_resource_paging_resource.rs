//! A paged list of log entries.

use crate::models;
use serde::{Deserialize, Serialize};

/// A page of [`LogResource`](crate::models::LogResource) results.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogResourcePagingResource {
    /// The current page number.
    pub page: Option<i32>,
    /// The number of records per page.
    pub page_size: Option<i32>,
    /// The field results are sorted by.
    pub sort_key: Option<String>,
    /// The sort direction applied to [`sort_key`](Self::sort_key).
    pub sort_direction: Option<models::SortDirection>,
    /// The total number of records across all pages.
    pub total_records: Option<i32>,
    /// The log entries on this page.
    pub records: Option<Vec<models::LogResource>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
