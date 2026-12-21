//! Quality profiles: which qualities Sonarr accepts and upgrades to.

use sonarr_core::SonarrClient;
use sonarr_core::models::{QualityProfileId, QualityProfileResource};

use crate::{Operation, Spec};

/// Lists every quality profile.
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<QualityProfileResource>;
    const SPEC: Spec = spec! {
        cli: ("quality-profiles", "list", "List all quality profiles"),
        mcp: (
            "sonarr_list_quality_profiles",
            "List quality profiles",
            "List all quality profiles"
        ),
        policy: READ,
        view: QUALITY_PROFILES,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.quality_profiles().list().await
    }
}

/// Shows one quality profile.
pub struct Get;

impl Operation for Get {
    type Params = QualityProfileId;
    type Output = QualityProfileResource;
    const SPEC: Spec = spec! {
        cli: ("quality-profiles", "get", "Show a single quality profile by id"),
        mcp: (
            "sonarr_get_quality_profile",
            "Get quality profile",
            "Get a single quality profile by id"
        ),
        policy: READ,
        view: QUALITY_PROFILES,
    };

    async fn call(
        client: &SonarrClient,
        id: QualityProfileId,
    ) -> sonarr_core::Result<Self::Output> {
        client.quality_profiles().get(id).await
    }
}

/// Creates a quality profile.
pub struct Create;

impl Operation for Create {
    type Params = QualityProfileResource;
    type Output = QualityProfileResource;
    const SPEC: Spec = spec! {
        cli: (
            "quality-profiles",
            "create",
            "Create a quality profile from a JSON file (or `-` for stdin)"
        ),
        mcp: (
            "sonarr_create_quality_profile",
            "Create quality profile",
            "Create a quality profile from a whole `resource` without an id; start from sonarr_get_quality_profile_schema"
        ),
        policy: CLOSED_CREATE,
        view: QUALITY_PROFILES,
    };

    async fn call(
        client: &SonarrClient,
        resource: QualityProfileResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.quality_profiles().create(resource).await
    }
}

/// Replaces a quality profile.
pub struct Update;

impl Operation for Update {
    type Params = QualityProfileResource;
    type Output = QualityProfileResource;
    const SPEC: Spec = spec! {
        cli: (
            "quality-profiles",
            "update",
            "Replace a quality profile from JSON (must include its id); file or `-` for stdin"
        ),
        mcp: (
            "sonarr_update_quality_profile",
            "Update quality profile",
            "Replace a quality profile with a whole `resource`, as sonarr_get_quality_profile returns it, edited"
        ),
        policy: CLOSED_UPDATE,
        view: QUALITY_PROFILES,
    };

    async fn call(
        client: &SonarrClient,
        resource: QualityProfileResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.quality_profiles().update(resource).await
    }
}

/// Deletes a quality profile.
pub struct Delete;

impl Operation for Delete {
    type Params = QualityProfileId;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("quality-profiles", "delete", "Delete a quality profile by id"),
        mcp: (
            "sonarr_delete_quality_profile",
            "Delete quality profile",
            "Delete a quality profile by id"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(
        client: &SonarrClient,
        id: QualityProfileId,
    ) -> sonarr_core::Result<Self::Output> {
        client.quality_profiles().delete(id).await
    }
}

/// Shows the server-built template a new quality profile starts from.
pub struct Schema;

impl Operation for Schema {
    const JSON_ONLY: bool = true;
    type Params = ();
    type Output = QualityProfileResource;
    const SPEC: Spec = spec! {
        cli: (
            "quality-profiles",
            "schema",
            "Print a server-built template profile (starting JSON for `create`)"
        ),
        mcp: (
            "sonarr_get_quality_profile_schema",
            "Get quality profile schema",
            "Get a server-built template quality profile to use as the basis for create"
        ),
        policy: READ,
        view: QUALITY_PROFILES,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.quality_profiles().schema().await
    }
}
