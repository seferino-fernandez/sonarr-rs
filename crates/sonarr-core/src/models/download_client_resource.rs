//! Configured download clients (e.g. usenet or torrent clients).

use crate::models;
use serde::{Deserialize, Serialize};

/// A download client Sonarr sends releases to.
#[serde_with::skip_serializing_none]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadClientResource {
    /// Sonarr's database id for the download client.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::DownloadClientId>,
    /// The download client's display name.
    pub name: Option<String>,
    /// The implementation's configuration fields.
    pub fields: Option<Vec<models::Field>>,
    /// The implementation's display name.
    pub implementation_name: Option<String>,
    /// The download client implementation's type name.
    pub implementation: Option<String>,
    /// The name of the settings schema this implementation uses.
    pub config_contract: Option<String>,
    /// A link to more information about this download client.
    pub info_link: Option<String>,
    /// A status message from the download client provider.
    pub message: Option<models::ProviderMessage>,
    /// Ids of tags applied to this download client.
    pub tags: Option<Vec<models::TagId>>,
    /// Preset configurations users can choose from for this implementation.
    pub presets: Option<Vec<DownloadClientResource>>,
    /// Whether the download client is enabled.
    pub enable: Option<bool>,
    /// The protocol this download client handles.
    pub protocol: Option<models::DownloadProtocol>,
    /// The download client's priority relative to others of the same
    /// protocol.
    pub priority: Option<i32>,
    /// Remove completed downloads from the client after import.
    pub remove_completed_downloads: Option<bool>,
    /// Remove failed downloads from the client.
    pub remove_failed_downloads: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
