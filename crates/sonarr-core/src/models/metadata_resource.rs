//! Configured metadata providers Sonarr writes alongside media files.

use crate::models;
use serde::{Deserialize, Serialize};

/// A metadata provider (e.g. writes `.nfo` files or images for a media
/// center).
#[serde_with::skip_serializing_none]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataResource {
    /// Sonarr's database id for the metadata provider.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::MetadataId>,
    /// The metadata provider's display name.
    pub name: Option<String>,
    /// The implementation's configuration fields.
    pub fields: Option<Vec<models::Field>>,
    /// The implementation's display name.
    pub implementation_name: Option<String>,
    /// The metadata implementation's type name.
    pub implementation: Option<String>,
    /// The name of the settings schema this implementation uses.
    pub config_contract: Option<String>,
    /// A link to more information about this metadata provider.
    pub info_link: Option<String>,
    /// A status message from the metadata provider.
    pub message: Option<models::ProviderMessage>,
    /// Ids of tags applied to this metadata provider.
    pub tags: Option<Vec<models::TagId>>,
    /// Preset configurations users can choose from for this implementation.
    pub presets: Option<Vec<MetadataResource>>,
    /// Whether the metadata provider is enabled.
    pub enable: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
