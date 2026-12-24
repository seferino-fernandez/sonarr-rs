//! The five provider kinds: indexers, download clients, notifications,
//! import lists and metadata.
//!
//! [`SonarrClient::providers`](crate::SonarrClient::providers) returns the
//! [`Providers`] handle for one kind, such as
//! `client.providers::<Indexer>().list()`.

mod handle;
mod kinds;
mod test_results;
mod write_guard;

pub use handle::Providers;
pub use kinds::{
    BulkProviderKind, DownloadClient, ImportList, Indexer, Metadata, Notification, ProviderId,
    ProviderKind, ProviderResource,
};
pub use test_results::{ProviderTestAllResult, ProviderTestResult, ProviderValidationFailure};
