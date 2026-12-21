//! The lifecycle status of a command.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The lifecycle status of a
    /// [`CommandResource`](crate::models::CommandResource).
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum CommandStatus {
        /// The command is waiting to run.
        Queued => "queued",
        /// The command is currently running.
        Started => "started",
        /// The command finished running.
        Completed => "completed",
        /// The command failed.
        Failed => "failed",
        /// The command was aborted.
        Aborted => "aborted",
        /// The command was cancelled.
        Cancelled => "cancelled",
        /// The command was left in an inconsistent state (e.g. after a restart).
        Orphaned => "orphaned",
    }
}
