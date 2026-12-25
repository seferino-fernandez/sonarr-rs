//! The download queue.

use sonarr_core::client::QueueQuery;
use sonarr_core::models::{
    QueueItemId, QueueResource, QueueResourcePagingResource, QueueStatusResource,
};
use sonarr_core::requests::Paging;
use sonarr_core::{Error, SonarrClient};

use super::Page;
use crate::{Operation, Spec};

/// Lists one page of queued downloads.
pub struct List;

impl Operation for List {
    type Params = Page<QueueQuery>;
    type Output = QueueResourcePagingResource;
    const SPEC: Spec = spec! {
        cli: ("queue", "list", "List queued downloads (paged)"),
        mcp: (
            "sonarr_list_queue",
            "List queue",
            "List the download queue (paged); embeds each item's series and episode unless include_series / include_episode is false"
        ),
        policy: READ,
        view: QUEUE_PAGE,
    };

    async fn call(
        client: &SonarrClient,
        page: Page<QueueQuery>,
    ) -> sonarr_core::Result<Self::Output> {
        client.queue().list(page.paging, page.query).await
    }
}

/// Shows aggregate queue counts and error and warning flags.
pub struct Status;

impl Operation for Status {
    type Params = ();
    type Output = QueueStatusResource;
    const SPEC: Spec = spec! {
        cli: ("queue", "status", "Show aggregate queue counts and error/warning flags"),
        mcp: (
            "sonarr_get_queue_status",
            "Get queue status",
            "Aggregate queue counts and error/warning flags"
        ),
        policy: READ,
        view: QUEUE_STATUS,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<QueueStatusResource> {
        client.queue().status().await
    }
}

/// Shows one queue item.
///
/// Sonarr has no endpoint for one queue item, so this reads the whole queue,
/// sized by the queue status, and picks the item out.
pub struct Get;

impl Operation for Get {
    type Params = QueueItemId;
    type Output = QueueResource;
    const SPEC: Spec = spec! {
        cli: ("queue", "get", "Show a single queue item as a detail card"),
        mcp: none,
        policy: READ,
        view: QUEUE_ITEM,
    };

    async fn call(client: &SonarrClient, id: QueueItemId) -> sonarr_core::Result<QueueResource> {
        let queue = client.queue();
        let total = queue.status().await?.total_count.unwrap_or(0);
        let paging = Paging {
            page: Some(1),
            page_size: Some(u32::try_from(total).unwrap_or(0).max(1)),
            ..Paging::default()
        };
        let query = QueueQuery {
            include_series: Some(true),
            include_episode: Some(true),
            ..QueueQuery::default()
        };
        queue
            .list(paging, query)
            .await?
            .records
            .unwrap_or_default()
            .into_iter()
            .find(|item| item.id == Some(id))
            .ok_or_else(|| Error::NotFound {
                kind: "Queue item",
                id: id.to_string(),
                response: None,
            })
    }
}

/// Force-grabs a pending or delayed queue item.
pub struct Grab;

impl Operation for Grab {
    type Params = QueueItemId;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("queue", "grab", "Force-grab a pending/delayed queue item"),
        mcp: (
            "sonarr_grab_queue_item",
            "Grab queue item",
            "Force-grab a pending/delayed queue item by id"
        ),
        policy: EXTERNAL_ACTION,
        view: RECEIPT,
    };

    async fn call(client: &SonarrClient, id: QueueItemId) -> sonarr_core::Result<()> {
        client.queue().grab(id).await
    }
}

/// Force-grabs several pending or delayed queue items.
pub struct BulkGrab;

impl Operation for BulkGrab {
    type Params = Vec<QueueItemId>;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("queue", "bulk-grab", "Force-grab several pending/delayed queue items"),
        mcp: (
            "sonarr_grab_queue_items",
            "Grab queue items",
            "Force-grab several pending/delayed queue items"
        ),
        policy: EXTERNAL_ACTION,
        view: RECEIPT,
    };

    async fn call(client: &SonarrClient, ids: Vec<QueueItemId>) -> sonarr_core::Result<()> {
        client.queue().bulk_grab(ids).await
    }
}

pub use sonarr_core::client::QueueRemoval as Removal;

/// Removes a queue item.
pub struct Remove;

impl Operation for Remove {
    type Params = (QueueItemId, Removal);
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("queue", "delete", "Remove a queue item"),
        mcp: (
            "sonarr_remove_queue_item",
            "Remove queue item",
            "Remove a queue item (optionally blocklist / remove from client). change_category true only takes effect with remove_from_client false: Sonarr then marks the download imported in the client instead of removing it"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(
        client: &SonarrClient,
        (id, removal): (QueueItemId, Removal),
    ) -> sonarr_core::Result<()> {
        client.queue().delete(id, removal).await
    }
}

/// Removes several queue items at once.
pub struct BulkRemove;

impl Operation for BulkRemove {
    type Params = (Vec<QueueItemId>, Removal);
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("queue", "bulk-delete", "Remove several queue items at once"),
        mcp: (
            "sonarr_remove_queue_items",
            "Remove queue items",
            "Remove several queue items at once. change_category true only takes effect with remove_from_client false: Sonarr then marks the download imported in the client instead of removing it"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(
        client: &SonarrClient,
        (ids, removal): (Vec<QueueItemId>, Removal),
    ) -> sonarr_core::Result<()> {
        client.queue().bulk_delete(ids, removal).await
    }
}
