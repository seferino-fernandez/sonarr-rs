//! The kinds of cover image Sonarr serves.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The kind of a [`MediaCover`](crate::models::MediaCover) image.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum MediaCoverTypes {
        /// The cover type is not known.
        Unknown => "unknown",
        /// A poster image.
        Poster => "poster",
        /// A banner image.
        Banner => "banner",
        /// A fan art image.
        Fanart => "fanart",
        /// A screenshot image.
        Screenshot => "screenshot",
        /// A headshot image.
        Headshot => "headshot",
        /// A clear logo image.
        Clearlogo => "clearlogo",
    }
}
