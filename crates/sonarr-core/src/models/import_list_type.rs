//! The kind of source an import list pulls series from.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The kind of source an import list pulls series from.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum ImportListType {
        /// Series synced from another *arr application.
        Program => "program",
        /// Series synced from a Plex library.
        Plex => "plex",
        /// Series synced from a Trakt list.
        Trakt => "trakt",
        /// Series synced from a Simkl list.
        Simkl => "simkl",
        /// Series synced from another kind of source.
        OtherSource => "other",
        /// Series synced from a custom, user-configured source.
        Advanced => "advanced",
    }
}
