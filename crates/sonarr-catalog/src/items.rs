//! Collection results and their optional paging metadata.

use serde::Serialize;

/// A collection result, with the paging of a paged read.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
pub struct Items<T> {
    /// The returned items.
    pub items: Vec<T>,
    /// How many items were returned.
    pub count: usize,
    /// One-based page number of a paged read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    /// Requested page size of a paged read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_size: Option<u32>,
    /// Records matching a paged read across every page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_records: Option<u64>,
}

impl<T> From<Vec<T>> for Items<T> {
    fn from(items: Vec<T>) -> Self {
        Self {
            count: items.len(),
            items,
            page: None,
            page_size: None,
            total_records: None,
        }
    }
}

impl<T> Items<T> {
    /// These items with the paging Sonarr reported; a negative value is left
    /// out.
    #[must_use]
    pub fn paged(self, page: Option<i32>, page_size: Option<i32>, total: Option<i32>) -> Self {
        Self {
            page: page.and_then(|value| u32::try_from(value).ok()),
            page_size: page_size.and_then(|value| u32::try_from(value).ok()),
            total_records: total.and_then(|value| u64::try_from(value).ok()),
            ..self
        }
    }
}
