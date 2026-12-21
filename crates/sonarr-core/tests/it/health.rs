//! Offline integration tests for `SonarrClient::health()`.

use sonarr_core::Method;

use crate::common::{client_for, fixture, memory};

#[tokio::test]
async fn health_parses_wiki_url_as_string_null_and_absent() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/health", 200, fixture("v3", "health"));

    let items = client_for(&memory).system().health().await.unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(
        items[0].wiki_url,
        Some("https://wiki.servarr.com/sonarr/system#indexers-are-unavailable".to_string())
    );
    assert_eq!(items[1].wiki_url, None);
    assert_eq!(items[2].wiki_url, None);
}
