//! What triggered a command's execution.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// What triggered a [`CommandResource`](crate::models::CommandResource)'s
    /// execution.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum CommandTrigger {
        /// The trigger is not specified.
        Unspecified => "unspecified",
        /// Triggered manually by a user.
        Manual => "manual",
        /// Triggered by a scheduled task.
        Scheduled => "scheduled",
    }
}
