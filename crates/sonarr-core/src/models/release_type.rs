//! What kind of episode grouping a release represents.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// What kind of episode grouping a release represents.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum ReleaseType {
        /// The release type could not be determined.
        Unknown => "unknown",
        /// The release contains a single episode.
        SingleEpisode => "singleEpisode",
        /// The release contains multiple episodes.
        MultiEpisode => "multiEpisode",
        /// The release contains a full season pack.
        SeasonPack => "seasonPack",
    }
}
