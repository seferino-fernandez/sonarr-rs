//! A client for handlers built in unit tests.

use sonarr_core::SonarrClient;
use sonarr_core::testing::InMemory;

/// A client whose Sonarr answers nothing.
pub(crate) fn client() -> SonarrClient {
    SonarrClient::builder()
        .in_memory(InMemory::new())
        .build()
        .expect("an in-memory client builds")
}
