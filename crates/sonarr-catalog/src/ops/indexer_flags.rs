//! The flags an indexer can set on a release.

use sonarr_core::SonarrClient;
use sonarr_core::models::IndexerFlagResource;

use crate::{Operation, Spec};

/// Lists the indexer flags.
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<IndexerFlagResource>;
    const SPEC: Spec = spec! {
        cli: (
            "indexer-flags",
            "list",
            "List indexer flags (ids are the bit values summed into an episode file's indexerFlags)"
        ),
        mcp: (
            "sonarr_list_indexer_flags",
            "List indexer flags",
            "List indexer flags; each id is a bit value summed into an episode file's indexerFlags"
        ),
        policy: READ,
        view: INDEXER_FLAGS,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.indexer_flags().list().await
    }
}
