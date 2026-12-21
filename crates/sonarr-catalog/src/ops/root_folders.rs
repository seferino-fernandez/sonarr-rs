//! Root folders: the folders series are stored under.

use sonarr_core::SonarrClient;
use sonarr_core::models::{RootFolderId, RootFolderResource};

use crate::{Operation, Spec};

/// Lists every root folder.
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<RootFolderResource>;
    const SPEC: Spec = spec! {
        cli: ("root-folders", "list", "List configured root folders"),
        mcp: (
            "sonarr_list_root_folders",
            "List root folders",
            "List configured root folders"
        ),
        policy: READ,
        view: ROOT_FOLDERS,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.root_folders().list().await
    }
}

/// Shows one root folder.
pub struct Get;

impl Operation for Get {
    type Params = RootFolderId;
    type Output = RootFolderResource;
    const SPEC: Spec = spec! {
        cli: ("root-folders", "get", "Show a single root folder by id"),
        mcp: (
            "sonarr_get_root_folder",
            "Get root folder",
            "Get a single root folder by id"
        ),
        policy: READ,
        view: ROOT_FOLDERS,
    };

    async fn call(client: &SonarrClient, id: RootFolderId) -> sonarr_core::Result<Self::Output> {
        client.root_folders().get(id).await
    }
}

/// Adds a root folder.
pub struct Create;

impl Operation for Create {
    type Params = RootFolderResource;
    type Output = RootFolderResource;
    const SPEC: Spec = spec! {
        cli: ("root-folders", "create", "Register a new root folder"),
        mcp: (
            "sonarr_add_root_folder",
            "Add root folder",
            "Register a new root folder by path"
        ),
        policy: CLOSED_CREATE,
        view: ROOT_FOLDERS,
    };

    async fn call(
        client: &SonarrClient,
        resource: RootFolderResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.root_folders().create(resource).await
    }
}

/// Removes a root folder.
pub struct Delete;

impl Operation for Delete {
    type Params = RootFolderId;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("root-folders", "delete", "Remove a root folder"),
        mcp: (
            "sonarr_delete_root_folder",
            "Delete root folder",
            "Remove a root folder by id"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(client: &SonarrClient, id: RootFolderId) -> sonarr_core::Result<Self::Output> {
        client.root_folders().delete(id).await
    }
}
