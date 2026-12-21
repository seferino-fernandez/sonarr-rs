//! How a backup was created.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// How a [`BackupResource`](crate::models::BackupResource) was created.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum BackupType {
        /// Created by the scheduled backup task.
        Scheduled => "scheduled",
        /// Created manually by a user.
        Manual => "manual",
        /// Created automatically before an application update.
        Update => "update",
    }
}
