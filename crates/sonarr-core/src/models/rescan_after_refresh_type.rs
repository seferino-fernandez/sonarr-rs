//! When Sonarr rescans a series' files after a refresh.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// When Sonarr rescans a series' files after refreshing it.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum RescanAfterRefreshType {
        /// Always rescan after a refresh.
        Always => "always",
        /// Only rescan after a manually triggered refresh.
        AfterManual => "afterManual",
        /// Never rescan after a refresh.
        Never => "never",
    }
}
