//! Auto-tagging rules: tags applied to series that match.

use sonarr_core::SonarrClient;
use sonarr_core::models::{AutoTaggingId, AutoTaggingResource, AutoTaggingSpecificationSchema};

use crate::{Operation, Spec};

/// Lists every auto-tagging rule.
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<AutoTaggingResource>;
    const SPEC: Spec = spec! {
        cli: ("auto-tagging", "list", "List all auto-tagging rules"),
        mcp: (
            "sonarr_list_auto_tagging",
            "List auto tagging",
            "List auto-tagging rules (which apply tags to series matching their specifications)"
        ),
        policy: READ,
        view: AUTO_TAGGING,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.auto_tagging().list().await
    }
}

/// Shows one auto-tagging rule.
pub struct Get;

impl Operation for Get {
    type Params = AutoTaggingId;
    type Output = AutoTaggingResource;
    const SPEC: Spec = spec! {
        cli: ("auto-tagging", "get", "Show a single auto-tagging rule by id"),
        mcp: (
            "sonarr_get_auto_tagging",
            "Get auto tagging",
            "Get one auto-tagging rule by id"
        ),
        policy: READ,
        view: AUTO_TAGGING,
    };

    async fn call(client: &SonarrClient, id: AutoTaggingId) -> sonarr_core::Result<Self::Output> {
        client.auto_tagging().get(id).await
    }
}

/// Lists the specification implementations an auto-tagging rule can use.
pub struct Schema;

impl Operation for Schema {
    const JSON_ONLY: bool = true;
    type Params = ();
    type Output = Vec<AutoTaggingSpecificationSchema>;
    const SPEC: Spec = spec! {
        cli: (
            "auto-tagging",
            "schema",
            "Show the catalog of available specification implementations (always JSON)"
        ),
        mcp: (
            "sonarr_get_auto_tagging_schema",
            "Get auto tagging schema",
            "List available auto-tagging specification implementations"
        ),
        policy: READ,
        view: SPECIFICATION_SCHEMA,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.auto_tagging().schema().await
    }
}

/// Creates an auto-tagging rule.
pub struct Create;

impl Operation for Create {
    type Params = AutoTaggingResource;
    type Output = AutoTaggingResource;
    const SPEC: Spec = spec! {
        cli: (
            "auto-tagging",
            "create",
            "Create an auto-tagging rule from a complete JSON object (a file path, or `-` for stdin)"
        ),
        mcp: (
            "sonarr_create_auto_tagging",
            "Create auto tagging",
            "Create an auto-tagging rule from a whole `resource` without an id: a `name`, `tags` and `specifications` built from sonarr_get_auto_tagging_schema"
        ),
        policy: CLOSED_CREATE,
        view: AUTO_TAGGING,
    };

    async fn call(
        client: &SonarrClient,
        resource: AutoTaggingResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.auto_tagging().create(resource).await
    }
}

/// Replaces an auto-tagging rule.
pub struct Update;

impl Operation for Update {
    type Params = AutoTaggingResource;
    type Output = AutoTaggingResource;
    const SPEC: Spec = spec! {
        cli: (
            "auto-tagging",
            "update",
            "Replace an auto-tagging rule from a complete JSON object (id read from the body)"
        ),
        mcp: (
            "sonarr_update_auto_tagging",
            "Update auto tagging",
            "Replace an auto-tagging rule with a whole `resource`, as sonarr_get_auto_tagging returns it, edited"
        ),
        policy: CLOSED_UPDATE,
        view: AUTO_TAGGING,
    };

    async fn call(
        client: &SonarrClient,
        resource: AutoTaggingResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.auto_tagging().update(resource).await
    }
}

/// Deletes an auto-tagging rule.
pub struct Delete;

impl Operation for Delete {
    type Params = AutoTaggingId;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("auto-tagging", "delete", "Delete an auto-tagging rule by id"),
        mcp: (
            "sonarr_delete_auto_tagging",
            "Delete auto tagging",
            "Delete an auto-tagging rule by id"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(client: &SonarrClient, id: AutoTaggingId) -> sonarr_core::Result<Self::Output> {
        client.auto_tagging().delete(id).await
    }
}
