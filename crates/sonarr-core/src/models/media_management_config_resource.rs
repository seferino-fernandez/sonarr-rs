//! Sonarr's media management settings: import behavior, file naming
//! side-effects, permissions, and disk handling.

use crate::models;
use serde::{Deserialize, Serialize};

/// Sonarr's media management settings (import behavior, permissions, and
/// disk handling).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaManagementConfigResource {
    /// Sonarr's database id for the media management config.
    pub id: Option<i32>,
    /// Whether episodes are unmonitored automatically once they have
    /// already been downloaded.
    pub auto_unmonitor_previously_downloaded_episodes: Option<bool>,
    /// The folder deleted files are moved to instead of being removed outright.
    pub recycle_bin: Option<String>,
    /// How many days files are kept in the recycle bin before being purged.
    pub recycle_bin_cleanup_days: Option<i32>,
    /// Whether propers and repacks are preferred, downloaded, or ignored.
    pub download_propers_and_repacks: Option<models::ProperDownloadTypes>,
    /// Whether an empty folder is created for a series as soon as it is
    /// added.
    pub create_empty_series_folders: Option<bool>,
    /// Whether empty series and season folders are deleted during disk
    /// scans.
    pub delete_empty_folders: Option<bool>,
    /// Which date Sonarr applies to imported files.
    pub file_date: Option<models::FileDateType>,
    /// When Sonarr rescans a series' folder after refreshing it.
    pub rescan_after_refresh: Option<models::RescanAfterRefreshType>,
    /// Whether Sonarr sets file permissions after importing, on Linux.
    pub set_permissions_linux: Option<bool>,
    /// The chmod value applied to folders.
    pub chmod_folder: Option<String>,
    /// The group ownership applied to imported files and folders.
    pub chown_group: Option<String>,
    /// When an episode's title must be known before it can be imported.
    pub episode_title_required: Option<models::EpisodeTitleRequiredType>,
    /// Whether the free disk space check is skipped when importing.
    pub skip_free_space_check_when_importing: Option<bool>,
    /// The minimum free disk space required for an import to proceed.
    pub minimum_free_space_when_importing: Option<i32>,
    /// Whether hardlinks are used instead of copying files during import,
    /// when possible.
    pub copy_using_hardlinks: Option<bool>,
    /// Whether a custom script handles importing instead of Sonarr's
    /// built-in import logic.
    pub use_script_import: Option<bool>,
    /// Path to the script used for custom import handling.
    pub script_import_path: Option<String>,
    /// Whether extra files alongside the media file are imported too.
    pub import_extra_files: Option<bool>,
    /// The file extensions treated as extra files during import.
    pub extra_file_extensions: Option<String>,
    /// Whether Sonarr extracts media info (codecs, streams, and similar)
    /// from imported files.
    pub enable_media_info: Option<bool>,
    /// When a season pack may replace episodes already on disk.
    pub season_pack_upgrade: Option<models::SeasonPackUpgradeType>,
    /// The threshold a season pack must meet when
    /// [`season_pack_upgrade`](Self::season_pack_upgrade) is `threshold`.
    #[serde(serialize_with = "models::serialize_decimal")]
    pub season_pack_upgrade_threshold: Option<f64>,
    /// Whether to skip the free disk space check before grabbing a release.
    pub skip_free_space_check_when_grabbing: Option<bool>,
    /// User-defined file extensions that Sonarr rejects on import.
    pub user_rejected_extensions: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
