//! When a season pack may upgrade episodes already on disk.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// When Sonarr lets a season pack replace episodes already on disk.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum SeasonPackUpgradeType {
        /// When the pack upgrades all of the season's episodes.
        All => "all",
        /// When the pack meets the configured
        /// [`season_pack_upgrade_threshold`](crate::models::MediaManagementConfigResource::season_pack_upgrade_threshold).
        Threshold => "threshold",
        /// When the pack upgrades any of the season's episodes.
        Any => "any",
    }
}
