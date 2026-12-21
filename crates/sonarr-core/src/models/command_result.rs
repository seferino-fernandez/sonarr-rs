//! The outcome of a completed command.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The outcome of a completed
    /// [`CommandResource`](crate::models::CommandResource).
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum CommandResult {
        /// The outcome is not known.
        Unknown => "unknown",
        /// The command completed successfully.
        Successful => "successful",
        /// The command did not complete successfully.
        Unsuccessful => "unsuccessful",
        /// The outcome could not be determined.
        Indeterminate => "indeterminate",
    }
}
