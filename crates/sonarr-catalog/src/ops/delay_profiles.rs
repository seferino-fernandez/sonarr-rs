//! Delay profiles: how long Sonarr waits for a better release.

use sonarr_core::SonarrClient;
use sonarr_core::models::{DelayProfileId, DelayProfileResource};

use crate::{Operation, Spec};

/// Lists every delay profile.
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<DelayProfileResource>;
    const SPEC: Spec = spec! {
        cli: ("delay-profiles", "list", "List all delay profiles"),
        mcp: (
            "sonarr_list_delay_profiles",
            "List delay profiles",
            "List all delay profiles"
        ),
        policy: READ,
        view: DELAY_PROFILES,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.delay_profiles().list().await
    }
}

/// Shows one delay profile.
pub struct Get;

impl Operation for Get {
    type Params = DelayProfileId;
    type Output = DelayProfileResource;
    const SPEC: Spec = spec! {
        cli: ("delay-profiles", "get", "Show a single delay profile by id"),
        mcp: (
            "sonarr_get_delay_profile",
            "Get delay profile",
            "Get a single delay profile by id"
        ),
        policy: READ,
        view: DELAY_PROFILES,
    };

    async fn call(client: &SonarrClient, id: DelayProfileId) -> sonarr_core::Result<Self::Output> {
        client.delay_profiles().get(id).await
    }
}

/// Creates a delay profile.
pub struct Create;

impl Operation for Create {
    type Params = DelayProfileResource;
    type Output = DelayProfileResource;
    const SPEC: Spec = spec! {
        cli: (
            "delay-profiles",
            "create",
            "Create a delay profile from a JSON file (or `-` for stdin)"
        ),
        mcp: (
            "sonarr_create_delay_profile",
            "Create delay profile",
            "Create a delay profile from a whole `resource` without an id"
        ),
        policy: CLOSED_CREATE,
        view: DELAY_PROFILES,
    };

    async fn call(
        client: &SonarrClient,
        resource: DelayProfileResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.delay_profiles().create(resource).await
    }
}

/// Replaces a delay profile.
pub struct Update;

impl Operation for Update {
    type Params = DelayProfileResource;
    type Output = DelayProfileResource;
    const SPEC: Spec = spec! {
        cli: (
            "delay-profiles",
            "update",
            "Replace a delay profile from JSON (must include its id); file or `-` for stdin"
        ),
        mcp: (
            "sonarr_update_delay_profile",
            "Update delay profile",
            "Replace a delay profile with a full JSON resource (must include its id)"
        ),
        policy: CLOSED_UPDATE,
        view: DELAY_PROFILES,
    };

    async fn call(
        client: &SonarrClient,
        resource: DelayProfileResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.delay_profiles().update(resource).await
    }
}

/// Deletes a delay profile.
pub struct Delete;

impl Operation for Delete {
    type Params = DelayProfileId;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("delay-profiles", "delete", "Delete a delay profile by id"),
        mcp: (
            "sonarr_delete_delay_profile",
            "Delete delay profile",
            "Delete a delay profile by id"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(client: &SonarrClient, id: DelayProfileId) -> sonarr_core::Result<Self::Output> {
        client.delay_profiles().delete(id).await
    }
}

/// Moves a delay profile to be evaluated after another, or first.
pub struct Reorder;

impl Operation for Reorder {
    type Params = ReorderParams;
    type Output = Vec<DelayProfileResource>;
    const SPEC: Spec = spec! {
        cli: (
            "delay-profiles",
            "reorder",
            "Reorder a delay profile to evaluate after another (omit --after to move to the top)"
        ),
        mcp: (
            "sonarr_reorder_delay_profile",
            "Reorder delay profile",
            "Move a delay profile to evaluate after another (omit `after` to move to the top)"
        ),
        policy: CLOSED_UPDATE,
        view: DELAY_PROFILES,
    };

    async fn call(
        client: &SonarrClient,
        reorder: ReorderParams,
    ) -> sonarr_core::Result<Self::Output> {
        client
            .delay_profiles()
            .reorder(reorder.id, reorder.after)
            .await
    }
}

/// Where to move a delay profile.
#[derive(Clone, Copy, Debug)]
pub struct ReorderParams {
    /// The profile to move.
    pub id: DelayProfileId,
    /// The profile to evaluate it after; `None` moves it first.
    pub after: Option<DelayProfileId>,
}
