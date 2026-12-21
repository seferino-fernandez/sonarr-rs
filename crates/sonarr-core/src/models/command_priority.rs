//! The priority a queued command runs with.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The priority a queued command runs with.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum CommandPriority {
        /// Normal priority.
        Normal => "normal",
        /// High priority.
        High => "high",
        /// Low priority.
        Low => "low",
    }
}
