//! Whether newly added episodes of a monitored series start out monitored.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Whether newly discovered episodes of an already-added series are
    /// monitored.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum NewItemMonitorTypes {
        /// Monitor new episodes.
        All => "all",
        /// Do not monitor new episodes.
        None => "none",
    }
}
