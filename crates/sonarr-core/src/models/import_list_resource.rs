//! A configured import list Sonarr syncs series from.

use crate::models;
use serde::{Deserialize, Serialize};

/// A configured import list Sonarr syncs series from.
#[serde_with::skip_serializing_none]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportListResource {
    /// Sonarr's database id for the import list.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::ImportListId>,
    /// The import list's display name.
    pub name: Option<String>,
    /// The import list's configurable settings fields.
    pub fields: Option<Vec<models::Field>>,
    /// The underlying implementation's display name.
    pub implementation_name: Option<String>,
    /// The underlying implementation's class name.
    pub implementation: Option<String>,
    /// The name of the settings contract [`fields`](Self::fields) is validated
    /// against.
    pub config_contract: Option<String>,
    /// A link to further information about this import list.
    pub info_link: Option<String>,
    /// A status message surfaced from the import list, if any.
    pub message: Option<models::ProviderMessage>,
    /// Tag ids applied to series added by this import list.
    pub tags: Option<Vec<models::TagId>>,
    /// Preset configurations available for this implementation.
    pub presets: Option<Vec<ImportListResource>>,
    /// Whether series found by this import list are added automatically.
    pub enable_automatic_add: Option<bool>,
    /// Whether an episode search is triggered for series added by this
    /// import list.
    pub search_for_missing_episodes: Option<bool>,
    /// Which episodes are monitored on series added by this import list.
    pub should_monitor: Option<models::MonitorTypes>,
    /// Which newly aired episodes are monitored on series added by this
    /// import list.
    pub monitor_new_items: Option<models::NewItemMonitorTypes>,
    /// The root folder new series are added under.
    pub root_folder_path: Option<String>,
    /// The quality profile assigned to series added by this import list.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub quality_profile_id: Option<models::QualityProfileId>,
    /// The series type assigned to series added by this import list.
    pub series_type: Option<models::SeriesTypes>,
    /// Whether new series are given a season folder structure.
    pub season_folder: Option<bool>,
    /// The kind of source this import list pulls series from.
    pub list_type: Option<models::ImportListType>,
    /// The import list's position among other configured lists.
    pub list_order: Option<i32>,
    /// How often the list is refreshed, formatted as a duration string.
    pub min_refresh_interval: Option<String>,
    /// How the import list's tags are applied to series already in the library.
    pub tag_existing: Option<models::TagExistingType>,
    /// The language assigned to series added by this import list.
    pub language: Option<models::Language>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
