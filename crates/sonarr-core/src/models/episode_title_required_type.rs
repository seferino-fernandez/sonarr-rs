//! Whether an episode's title must be known before it can be imported.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// When Sonarr requires an episode's title to be known before importing it.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum EpisodeTitleRequiredType {
        /// Always require the episode title.
        Always => "always",
        /// Only require the episode title for bulk season releases.
        BulkSeasonReleases => "bulkSeasonReleases",
        /// Never require the episode title.
        Never => "never",
    }
}
