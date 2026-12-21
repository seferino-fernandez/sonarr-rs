//! A bulk edit applied to many series at once.

use crate::models;
use serde::{Deserialize, Serialize};

/// A request to bulk-edit settings across multiple series.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesEditorResource {
    /// Ids of the series to edit.
    pub series_ids: Option<Vec<models::SeriesId>>,
    /// Whether the series should be monitored.
    pub monitored: Option<bool>,
    /// Whether newly added episodes of the series should be monitored.
    pub monitor_new_items: Option<models::NewItemMonitorTypes>,
    /// The quality profile to assign to the series.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub quality_profile_id: Option<models::QualityProfileId>,
    /// The series type to assign to the series.
    pub series_type: Option<models::SeriesTypes>,
    /// Whether each season should be stored in its own subfolder.
    pub season_folder: Option<bool>,
    /// The root folder to move the series under.
    pub root_folder_path: Option<String>,
    /// Tag ids to apply to the series.
    pub tags: Option<Vec<models::TagId>>,
    /// How [`Self::tags`] is merged with the series' existing tags.
    pub apply_tags: Option<models::ApplyTags>,
    /// Whether to move the series' files to the new root folder.
    pub move_files: Option<bool>,
    /// Whether to delete the series' files.
    pub delete_files: Option<bool>,
    /// Whether to add the series to the import list exclusion list.
    pub add_import_list_exclusion: Option<bool>,
    /// The language to assign to the series.
    pub language: Option<models::Language>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
