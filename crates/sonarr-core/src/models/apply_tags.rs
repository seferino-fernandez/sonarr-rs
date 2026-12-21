//! How tags are merged during a bulk edit.

use super::wire_enum::wire_enum;

wire_enum! {
    request
    /// How the tags in a bulk edit request are applied to the existing tag set.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum ApplyTags {
        /// Add the given tags to the existing set.
        Add => "add",
        /// Remove the given tags from the existing set.
        Remove => "remove",
        /// Replace the existing tag set with the given tags.
        Replace => "replace",
    }
}
