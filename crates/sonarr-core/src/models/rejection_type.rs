//! Whether a rejection reason will clear on its own.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Whether a rejection reason is permanent or may clear on its own.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum RejectionType {
        /// The rejection will not clear on its own.
        Permanent => "permanent",
        /// The rejection may clear on a later attempt.
        Temporary => "temporary",
    }
}
