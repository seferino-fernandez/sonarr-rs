//! What Sonarr does with series that are removed from an import list.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// What Sonarr does with series that are removed from an import list.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum ListSyncLevelType {
        /// Do not take any action.
        Disabled => "disabled",
        /// Only log that the series was removed from the list.
        LogOnly => "logOnly",
        /// Keep the series but unmonitor it.
        KeepAndUnmonitor => "keepAndUnmonitor",
        /// Keep the series and tag it.
        KeepAndTag => "keepAndTag",
    }
}
