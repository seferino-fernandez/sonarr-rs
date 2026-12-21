//! Whether a series is continuing, ended, upcoming, or deleted.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Whether a series is continuing, ended, upcoming, or deleted.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum SeriesStatusType {
        /// The series is still airing new episodes.
        Continuing => "continuing",
        /// The series has ended.
        Ended => "ended",
        /// The series has not yet aired.
        Upcoming => "upcoming",
        /// The series has been deleted from its source (e.g. TVDB).
        Deleted => "deleted",
    }
}
