//! The keys one merged tool dispatches on: a provider kind, a settings
//! section or a log source.

use schemars::JsonSchema;
use serde::Deserialize;

/// Which provider kind a provider tool works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
pub enum ProviderKindArg {
    /// Indexers.
    Indexer,
    /// Download clients.
    DownloadClient,
    /// Import lists.
    ImportList,
    /// Notifications (connections).
    Notification,
    /// Metadata consumers.
    Metadata,
}

/// Which provider kind a bulk provider tool works on; only these kinds have
/// bulk endpoints.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
pub enum BulkProviderKindArg {
    /// Indexers.
    Indexer,
    /// Download clients.
    DownloadClient,
    /// Import lists.
    ImportList,
}

/// Which settings section a settings tool reads or replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
pub enum SettingsSection {
    /// File and folder naming.
    Naming,
    /// Media management: importing, renaming and deleting files.
    MediaManagement,
    /// Indexer options shared by every indexer.
    Indexer,
    /// Download client options shared by every download client.
    DownloadClient,
    /// Import list options shared by every import list.
    ImportList,
}

/// Which log files a log-file tool reads: the application's or the
/// updater's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
pub enum LogSource {
    /// Sonarr's own log files.
    #[default]
    App,
    /// The updater's log files.
    Update,
}
