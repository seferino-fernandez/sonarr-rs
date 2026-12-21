//! Releases Sonarr will not grab again.

use sonarr_core::SonarrClient;
use sonarr_core::client::BlocklistQuery;
use sonarr_core::models::{BlocklistId, BlocklistResourcePagingResource};

use super::Page;
use crate::{Operation, Spec};

/// Lists one page of blocklist entries.
pub struct List;

impl Operation for List {
    type Params = Page<BlocklistQuery>;
    type Output = BlocklistResourcePagingResource;
    const SPEC: Spec = spec! {
        cli: ("blocklist", "list", "List blocklist entries (paged)"),
        mcp: (
            "sonarr_list_blocklist",
            "List blocklist",
            "List blocklist entries (paged)"
        ),
        policy: READ,
        view: BLOCKLIST_PAGE,
    };

    async fn call(
        client: &SonarrClient,
        page: Page<BlocklistQuery>,
    ) -> sonarr_core::Result<Self::Output> {
        client.blocklist().list(page.paging, page.query).await
    }
}

/// Removes one blocklist entry.
pub struct Remove;

impl Operation for Remove {
    type Params = BlocklistId;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("blocklist", "delete", "Remove a single blocklist entry"),
        mcp: (
            "sonarr_remove_blocklist_item",
            "Remove blocklist item",
            "Remove a single blocklist entry by id"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(client: &SonarrClient, id: BlocklistId) -> sonarr_core::Result<()> {
        client.blocklist().delete(id).await
    }
}

/// Removes every blocklist entry, returning how many were removed.
pub struct Clear;

impl Operation for Clear {
    type Params = ();
    type Output = usize;
    const SPEC: Spec = spec! {
        cli: ("blocklist", "clear", "Remove every blocklist entry"),
        mcp: (
            "sonarr_clear_blocklist",
            "Clear blocklist",
            "Remove every blocklist entry; the receipt counts them"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<usize> {
        client.blocklist().clear().await
    }
}
