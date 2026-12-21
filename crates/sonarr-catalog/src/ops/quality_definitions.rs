//! Quality definitions: the size bounds of each quality.

use sonarr_core::SonarrClient;
use sonarr_core::models::{
    QualityDefinitionId, QualityDefinitionLimitsResource, QualityDefinitionResource,
};

use crate::{Operation, Spec};

/// Lists every quality definition.
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<QualityDefinitionResource>;
    const SPEC: Spec = spec! {
        cli: ("quality-definitions", "list", "List all quality definitions"),
        mcp: (
            "sonarr_list_quality_definitions",
            "List quality definitions",
            "List all quality definitions"
        ),
        policy: READ,
        view: QUALITY_DEFINITIONS,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.quality_definitions().list().await
    }
}

/// Shows one quality definition.
pub struct Get;

impl Operation for Get {
    type Params = QualityDefinitionId;
    type Output = QualityDefinitionResource;
    const SPEC: Spec = spec! {
        cli: ("quality-definitions", "get", "Show a single quality definition by id"),
        mcp: (
            "sonarr_get_quality_definition",
            "Get quality definition",
            "Get a single quality definition by id"
        ),
        policy: READ,
        view: QUALITY_DEFINITIONS,
    };

    async fn call(
        client: &SonarrClient,
        id: QualityDefinitionId,
    ) -> sonarr_core::Result<Self::Output> {
        client.quality_definitions().get(id).await
    }
}

/// Replaces one quality definition.
pub struct Update;

impl Operation for Update {
    type Params = QualityDefinitionResource;
    type Output = QualityDefinitionResource;
    const SPEC: Spec = spec! {
        cli: (
            "quality-definitions",
            "update",
            "Replace a quality definition from a complete JSON object (id read from the body)"
        ),
        mcp: (
            "sonarr_update_quality_definition",
            "Update quality definition",
            "Replace one quality definition; pass the full object from sonarr_get_quality_definition"
        ),
        policy: CLOSED_UPDATE,
        view: QUALITY_DEFINITIONS,
    };

    async fn call(
        client: &SonarrClient,
        definition: QualityDefinitionResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.quality_definitions().update(definition).await
    }
}

/// Replaces several quality definitions at once.
pub struct BulkUpdate;

impl Operation for BulkUpdate {
    type Params = Vec<QualityDefinitionResource>;
    type Output = Vec<QualityDefinitionResource>;
    const SPEC: Spec = spec! {
        cli: (
            "quality-definitions",
            "bulk-edit",
            "Bulk-replace all definitions from a JSON array (file, or `-` for stdin)"
        ),
        mcp: (
            "sonarr_bulk_update_quality_definitions",
            "Bulk update quality definitions",
            "Replace every quality definition from a JSON array `resource`, each with its id, usually the edited result of sonarr_list_quality_definitions with `verbose`"
        ),
        policy: CLOSED_UPDATE,
        view: QUALITY_DEFINITIONS,
    };

    async fn call(
        client: &SonarrClient,
        definitions: Vec<QualityDefinitionResource>,
    ) -> sonarr_core::Result<Self::Output> {
        client.quality_definitions().bulk_update(definitions).await
    }
}

/// Shows the size bounds Sonarr accepts in a definition.
pub struct Limits;

impl Operation for Limits {
    type Params = ();
    type Output = QualityDefinitionLimitsResource;
    const SPEC: Spec = spec! {
        cli: ("quality-definitions", "limits", "Show the server-enforced min/max size bounds"),
        mcp: (
            "sonarr_get_quality_definition_limits",
            "Get quality definition limits",
            "Get the server-enforced min/max size bounds for quality definitions"
        ),
        policy: READ,
        view: QUALITY_DEFINITION_LIMITS,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.quality_definitions().limits().await
    }
}
