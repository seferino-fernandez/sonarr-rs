//! Paged list parameters.

/// One page of a paged list and the filters that select it.
#[derive(Clone, Debug, Default)]
pub struct Page<Q> {
    /// Page number, size and sort order.
    pub paging: sonarr_core::requests::Paging,
    /// Filters.
    pub query: Q,
}
