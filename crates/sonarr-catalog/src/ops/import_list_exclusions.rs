//! Import-list exclusions: series import lists must not add again.

use sonarr_core::SonarrClient;
use sonarr_core::models::{
    ImportListExclusionId, ImportListExclusionResource, ImportListExclusionResourcePagingResource,
};
use sonarr_core::requests::Paging;

use crate::{Operation, Spec};

/// Lists one page of import-list exclusions.
pub struct List;

impl Operation for List {
    type Params = Paging;
    type Output = ImportListExclusionResourcePagingResource;
    const SPEC: Spec = spec! {
        cli: ("exclusions", "list", "List import-list exclusions (paged)"),
        mcp: (
            "sonarr_list_exclusions",
            "List exclusions",
            "List import-list exclusions (paged)"
        ),
        policy: READ,
        view: EXCLUSION_PAGE,
    };

    async fn call(client: &SonarrClient, paging: Paging) -> sonarr_core::Result<Self::Output> {
        client.import_list_exclusions().paged(paging).await
    }
}

/// Shows one import-list exclusion.
pub struct Get;

impl Operation for Get {
    type Params = ImportListExclusionId;
    type Output = ImportListExclusionResource;
    const SPEC: Spec = spec! {
        cli: ("exclusions", "get", "Show one exclusion by id"),
        mcp: (
            "sonarr_get_exclusion",
            "Get exclusion",
            "Get one import-list exclusion by id"
        ),
        policy: READ,
        view: EXCLUSIONS,
    };

    async fn call(
        client: &SonarrClient,
        id: ImportListExclusionId,
    ) -> sonarr_core::Result<Self::Output> {
        client.import_list_exclusions().get(id).await
    }
}

/// Creates an import-list exclusion.
pub struct Create;

impl Operation for Create {
    type Params = ImportListExclusionResource;
    type Output = ImportListExclusionResource;
    const SPEC: Spec = spec! {
        cli: (
            "exclusions",
            "create",
            "Create an exclusion from a complete JSON object (no id in the body)"
        ),
        mcp: (
            "sonarr_create_exclusion",
            "Create exclusion",
            "Create an import-list exclusion from a whole `resource` ({tvdbId, title}) without an id; import lists then skip that series"
        ),
        policy: CLOSED_CREATE,
        view: EXCLUSIONS,
    };

    async fn call(
        client: &SonarrClient,
        resource: ImportListExclusionResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.import_list_exclusions().create(resource).await
    }
}

/// Replaces an import-list exclusion.
pub struct Update;

impl Operation for Update {
    type Params = ImportListExclusionResource;
    type Output = ImportListExclusionResource;
    const SPEC: Spec = spec! {
        cli: (
            "exclusions",
            "update",
            "Replace an exclusion from a complete JSON object (id read from the body)"
        ),
        mcp: (
            "sonarr_update_exclusion",
            "Update exclusion",
            "Replace an import-list exclusion with a whole `resource`, as sonarr_get_exclusion returns it, edited"
        ),
        policy: CLOSED_UPDATE,
        view: EXCLUSIONS,
    };

    async fn call(
        client: &SonarrClient,
        resource: ImportListExclusionResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.import_list_exclusions().update(resource).await
    }
}

/// Deletes an import-list exclusion.
pub struct Delete;

impl Operation for Delete {
    type Params = ImportListExclusionId;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("exclusions", "delete", "Delete an exclusion by id"),
        mcp: (
            "sonarr_delete_exclusion",
            "Delete exclusion",
            "Delete an import-list exclusion by id"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(
        client: &SonarrClient,
        id: ImportListExclusionId,
    ) -> sonarr_core::Result<Self::Output> {
        client.import_list_exclusions().delete(id).await
    }
}

/// Deletes several import-list exclusions.
pub struct BulkDelete;

impl Operation for BulkDelete {
    type Params = Vec<ImportListExclusionId>;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("exclusions", "bulk-delete", "Delete many exclusions by id"),
        mcp: (
            "sonarr_bulk_delete_exclusions",
            "Bulk delete exclusions",
            "Delete many import-list exclusions by id"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(
        client: &SonarrClient,
        ids: Vec<ImportListExclusionId>,
    ) -> sonarr_core::Result<Self::Output> {
        client.import_list_exclusions().bulk_delete(ids).await
    }
}
