//! How a series' episodes are numbered and matched.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// How a series' episodes are numbered and matched against releases.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum SeriesTypes {
        /// Standard season/episode numbering.
        Standard => "standard",
        /// Daily series, matched by air date instead of episode number.
        Daily => "daily",
        /// Anime series, matched using absolute episode numbering.
        Anime => "anime",
    }
}
