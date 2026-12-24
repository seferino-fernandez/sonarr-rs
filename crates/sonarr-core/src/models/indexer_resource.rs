//! A configured indexer Sonarr searches for releases.

use crate::models;
use serde::{Deserialize, Serialize};

/// A configured indexer Sonarr searches for releases.
#[serde_with::skip_serializing_none]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexerResource {
    /// Sonarr's database id for the indexer.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::IndexerId>,
    /// The indexer's display name.
    pub name: Option<String>,
    /// The indexer's configurable settings fields.
    pub fields: Option<Vec<models::Field>>,
    /// The underlying implementation's display name.
    pub implementation_name: Option<String>,
    /// The underlying implementation's class name.
    pub implementation: Option<String>,
    /// The name of the settings contract [`fields`](Self::fields) is validated
    /// against.
    pub config_contract: Option<String>,
    /// A link to further information about this indexer.
    pub info_link: Option<String>,
    /// A status message surfaced from the indexer, if any.
    pub message: Option<models::ProviderMessage>,
    /// Tag ids restricting which series this indexer is used for.
    pub tags: Option<Vec<models::TagId>>,
    /// Preset configurations available for this implementation.
    pub presets: Option<Vec<IndexerResource>>,
    /// Whether RSS sync is enabled for this indexer.
    pub enable_rss: Option<bool>,
    /// Whether automatic search uses this indexer.
    pub enable_automatic_search: Option<bool>,
    /// Whether interactive search uses this indexer.
    pub enable_interactive_search: Option<bool>,
    /// Whether this indexer implementation supports RSS sync.
    pub supports_rss: Option<bool>,
    /// Whether this indexer implementation supports search.
    pub supports_search: Option<bool>,
    /// The indexer's download protocol.
    pub protocol: Option<models::DownloadProtocol>,
    /// The indexer's search priority relative to other indexers.
    pub priority: Option<i32>,
    /// The maximum age, in days, a single episode release may be for a
    /// season search to still include it.
    pub season_search_maximum_single_episode_age: Option<i32>,
    /// The download client releases from this indexer are sent to.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub download_client_id: Option<models::DownloadClientId>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
