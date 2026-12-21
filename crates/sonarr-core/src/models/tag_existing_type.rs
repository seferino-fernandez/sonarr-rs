//! How an import list's tags reach series already in the library.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// How an import list applies its tags to series that are already in the
    /// library.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum TagExistingType {
        /// Leave existing series' tags unchanged.
        None => "none",
        /// Add the list's tags to existing series.
        Add => "add",
        /// Keep existing series' tags in sync with the list's tags.
        Sync => "sync",
    }
}
