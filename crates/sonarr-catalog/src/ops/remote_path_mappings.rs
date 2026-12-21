//! Remote path mappings: how a download client's paths map to Sonarr's.

use sonarr_core::SonarrClient;
use sonarr_core::models::{RemotePathMappingId, RemotePathMappingResource};

use crate::{Operation, Spec};

/// Lists every remote path mapping.
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<RemotePathMappingResource>;
    const SPEC: Spec = spec! {
        cli: ("remote-path-mappings", "list", "List remote path mappings"),
        mcp: (
            "sonarr_list_remote_path_mappings",
            "List remote path mappings",
            "List download-client remote path mappings"
        ),
        policy: READ,
        view: REMOTE_PATH_MAPPINGS,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.remote_path_mappings().list().await
    }
}

/// Shows one remote path mapping.
pub struct Get;

impl Operation for Get {
    type Params = RemotePathMappingId;
    type Output = RemotePathMappingResource;
    const SPEC: Spec = spec! {
        cli: ("remote-path-mappings", "get", "Show one mapping by id"),
        mcp: (
            "sonarr_get_remote_path_mapping",
            "Get remote path mapping",
            "Show one remote path mapping by id"
        ),
        policy: READ,
        view: REMOTE_PATH_MAPPINGS,
    };

    async fn call(
        client: &SonarrClient,
        id: RemotePathMappingId,
    ) -> sonarr_core::Result<Self::Output> {
        client.remote_path_mappings().get(id).await
    }
}

/// Adds a remote path mapping.
pub struct Create;

impl Operation for Create {
    type Params = RemotePathMappingResource;
    type Output = RemotePathMappingResource;
    const SPEC: Spec = spec! {
        cli: ("remote-path-mappings", "create", "Add a remote path mapping"),
        mcp: (
            "sonarr_add_remote_path_mapping",
            "Add remote path mapping",
            "Add a download-client remote path mapping"
        ),
        policy: CLOSED_CREATE,
        view: REMOTE_PATH_MAPPINGS,
    };

    async fn call(
        client: &SonarrClient,
        resource: RemotePathMappingResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.remote_path_mappings().create(resource).await
    }
}

/// Replaces a remote path mapping.
pub struct Update;

impl Operation for Update {
    type Params = RemotePathMappingResource;
    type Output = RemotePathMappingResource;
    const SPEC: Spec = spec! {
        cli: (
            "remote-path-mappings",
            "update",
            "Replace a remote path mapping (all three paths are required)"
        ),
        mcp: (
            "sonarr_update_remote_path_mapping",
            "Update remote path mapping",
            "Replace a download-client remote path mapping"
        ),
        policy: CLOSED_UPDATE,
        view: REMOTE_PATH_MAPPINGS,
    };

    async fn call(
        client: &SonarrClient,
        resource: RemotePathMappingResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.remote_path_mappings().update(resource).await
    }
}

/// Deletes a remote path mapping.
pub struct Delete;

impl Operation for Delete {
    type Params = RemotePathMappingId;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("remote-path-mappings", "delete", "Delete a remote path mapping"),
        mcp: (
            "sonarr_delete_remote_path_mapping",
            "Delete remote path mapping",
            "Delete a download-client remote path mapping by id"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(
        client: &SonarrClient,
        id: RemotePathMappingId,
    ) -> sonarr_core::Result<Self::Output> {
        client.remote_path_mappings().delete(id).await
    }
}
