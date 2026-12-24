//! Configured notification connections Sonarr sends events to.

use crate::models;
use serde::{Deserialize, Serialize};

/// A notification connection (e.g. Discord, Slack, a webhook) and which
/// events it is triggered for.
#[serde_with::skip_serializing_none]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationResource {
    /// Sonarr's database id for the notification.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::NotificationId>,
    /// The notification's display name.
    pub name: Option<String>,
    /// The implementation's configuration fields.
    pub fields: Option<Vec<models::Field>>,
    /// The implementation's display name.
    pub implementation_name: Option<String>,
    /// The notification implementation's type name.
    pub implementation: Option<String>,
    /// The name of the settings schema this implementation uses.
    pub config_contract: Option<String>,
    /// A link to more information about this notification.
    pub info_link: Option<String>,
    /// A status message from the notification provider.
    pub message: Option<models::ProviderMessage>,
    /// Ids of tags applied to this notification.
    pub tags: Option<Vec<models::TagId>>,
    /// Preset configurations users can choose from for this implementation.
    pub presets: Option<Vec<NotificationResource>>,
    /// A link associated with this notification provider.
    pub link: Option<String>,
    /// Send a notification when a release is grabbed.
    pub on_grab: Option<bool>,
    /// Send a notification when an episode is downloaded.
    pub on_download: Option<bool>,
    /// Send a notification when an episode file is upgraded.
    pub on_upgrade: Option<bool>,
    /// Send a notification when an import completes.
    pub on_import_complete: Option<bool>,
    /// Send a notification when files are renamed.
    pub on_rename: Option<bool>,
    /// Send a notification when a series is added.
    pub on_series_add: Option<bool>,
    /// Send a notification when a series is deleted.
    pub on_series_delete: Option<bool>,
    /// Send a notification when an episode file is deleted.
    pub on_episode_file_delete: Option<bool>,
    /// Send a notification when an episode file is deleted as part of an
    /// upgrade.
    pub on_episode_file_delete_for_upgrade: Option<bool>,
    /// Send a notification when a health check issue is detected.
    pub on_health_issue: Option<bool>,
    /// Whether health check warnings, not just errors, trigger a
    /// notification.
    pub include_health_warnings: Option<bool>,
    /// Send a notification when a health check issue is resolved.
    pub on_health_restored: Option<bool>,
    /// Send a notification when Sonarr installs an application update.
    pub on_application_update: Option<bool>,
    /// Send a notification when a download requires manual intervention.
    pub on_manual_interaction_required: Option<bool>,
    /// Whether the implementation supports the grab event.
    pub supports_on_grab: Option<bool>,
    /// Whether the implementation supports the download event.
    pub supports_on_download: Option<bool>,
    /// Whether the implementation supports the upgrade event.
    pub supports_on_upgrade: Option<bool>,
    /// Whether the implementation supports the import-complete event.
    pub supports_on_import_complete: Option<bool>,
    /// Whether the implementation supports the rename event.
    pub supports_on_rename: Option<bool>,
    /// Whether the implementation supports the series-add event.
    pub supports_on_series_add: Option<bool>,
    /// Whether the implementation supports the series-delete event.
    pub supports_on_series_delete: Option<bool>,
    /// Whether the implementation supports the episode-file-delete event.
    pub supports_on_episode_file_delete: Option<bool>,
    /// Whether the implementation supports the episode-file-delete-for-
    /// upgrade event.
    pub supports_on_episode_file_delete_for_upgrade: Option<bool>,
    /// Whether the implementation supports the health-issue event.
    pub supports_on_health_issue: Option<bool>,
    /// Whether the implementation supports the health-restored event.
    pub supports_on_health_restored: Option<bool>,
    /// Whether the implementation supports the application-update event.
    pub supports_on_application_update: Option<bool>,
    /// Whether the implementation supports the manual-interaction-required
    /// event.
    pub supports_on_manual_interaction_required: Option<bool>,
    /// The command used to test this notification.
    pub test_command: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
