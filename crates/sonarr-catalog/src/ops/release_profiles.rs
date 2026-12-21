//! Release profiles: required and ignored terms.

use sonarr_core::SonarrClient;
use sonarr_core::models::{ReleaseProfileId, ReleaseProfileResource};

use crate::{Operation, Spec};

/// Lists every release profile.
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<ReleaseProfileResource>;
    const SPEC: Spec = spec! {
        cli: ("release-profiles", "list", "List all release profiles"),
        mcp: (
            "sonarr_list_release_profiles",
            "List release profiles",
            "List all release profiles"
        ),
        policy: READ,
        view: RELEASE_PROFILES,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.release_profiles().list().await
    }
}

/// Shows one release profile.
pub struct Get;

impl Operation for Get {
    type Params = ReleaseProfileId;
    type Output = ReleaseProfileResource;
    const SPEC: Spec = spec! {
        cli: ("release-profiles", "get", "Show a single release profile by id"),
        mcp: (
            "sonarr_get_release_profile",
            "Get release profile",
            "Get a single release profile by id"
        ),
        policy: READ,
        view: RELEASE_PROFILES,
    };

    async fn call(
        client: &SonarrClient,
        id: ReleaseProfileId,
    ) -> sonarr_core::Result<Self::Output> {
        client.release_profiles().get(id).await
    }
}

/// Creates a release profile.
pub struct Create;

impl Operation for Create {
    type Params = ReleaseProfileResource;
    type Output = ReleaseProfileResource;
    const SPEC: Spec = spec! {
        cli: (
            "release-profiles",
            "create",
            "Create a release profile from a JSON file (or `-` for stdin)"
        ),
        mcp: (
            "sonarr_create_release_profile",
            "Create release profile",
            "Create a release profile from a whole `resource` without an id"
        ),
        policy: CLOSED_CREATE,
        view: RELEASE_PROFILES,
    };

    async fn call(
        client: &SonarrClient,
        resource: ReleaseProfileResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.release_profiles().create(resource).await
    }
}

/// Replaces a release profile.
pub struct Update;

impl Operation for Update {
    type Params = ReleaseProfileResource;
    type Output = ReleaseProfileResource;
    const SPEC: Spec = spec! {
        cli: (
            "release-profiles",
            "update",
            "Replace a release profile from JSON (must include its id); file or `-` for stdin"
        ),
        mcp: (
            "sonarr_update_release_profile",
            "Update release profile",
            "Replace a release profile with a full JSON resource (must include its id)"
        ),
        policy: CLOSED_UPDATE,
        view: RELEASE_PROFILES,
    };

    async fn call(
        client: &SonarrClient,
        resource: ReleaseProfileResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.release_profiles().update(resource).await
    }
}

/// Deletes a release profile.
pub struct Delete;

impl Operation for Delete {
    type Params = ReleaseProfileId;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("release-profiles", "delete", "Delete a release profile by id"),
        mcp: (
            "sonarr_delete_release_profile",
            "Delete release profile",
            "Delete a release profile by id"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(
        client: &SonarrClient,
        id: ReleaseProfileId,
    ) -> sonarr_core::Result<Self::Output> {
        client.release_profiles().delete(id).await
    }
}
