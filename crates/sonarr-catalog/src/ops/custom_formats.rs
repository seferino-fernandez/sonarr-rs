//! Custom formats: the release-scoring rules.

use sonarr_core::SonarrClient;
use sonarr_core::models::{CustomFormatId, CustomFormatResource};

use crate::{Operation, Spec};

/// Lists every custom format.
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<CustomFormatResource>;
    const SPEC: Spec = spec! {
        cli: ("custom-formats", "list", "List all custom formats"),
        mcp: (
            "sonarr_list_custom_formats",
            "List custom formats",
            "List custom formats (the central release-scoring mechanism)"
        ),
        policy: READ,
        view: CUSTOM_FORMATS,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.custom_formats().list().await
    }
}

/// Shows one custom format.
pub struct Get;

impl Operation for Get {
    type Params = CustomFormatId;
    type Output = CustomFormatResource;
    const SPEC: Spec = spec! {
        cli: ("custom-formats", "get", "Show a single custom format by id"),
        mcp: (
            "sonarr_get_custom_format",
            "Get custom format",
            "Get one custom format by id"
        ),
        policy: READ,
        view: CUSTOM_FORMATS,
    };

    async fn call(client: &SonarrClient, id: CustomFormatId) -> sonarr_core::Result<Self::Output> {
        client.custom_formats().get(id).await
    }
}

/// Lists the specification implementations a custom format can use.
pub struct Schema;

impl Operation for Schema {
    const JSON_ONLY: bool = true;
    type Params = ();
    type Output = serde_json::Value;
    const SPEC: Spec = spec! {
        cli: (
            "custom-formats",
            "schema",
            "Show the catalog of available specification implementations (always JSON)"
        ),
        mcp: (
            "sonarr_get_custom_format_schema",
            "Get custom format schema",
            "List available custom-format specification implementations"
        ),
        policy: READ,
        view: SPECIFICATION_SCHEMA,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.custom_formats().schema().await
    }
}

/// Creates a custom format.
pub struct Create;

impl Operation for Create {
    type Params = CustomFormatResource;
    type Output = CustomFormatResource;
    const SPEC: Spec = spec! {
        cli: (
            "custom-formats",
            "create",
            "Create a custom format from a complete JSON object (a file path, or `-` for stdin)"
        ),
        mcp: (
            "sonarr_create_custom_format",
            "Create custom format",
            "Create a custom format from a whole `resource` without an id, its `specifications` built from sonarr_get_custom_format_schema"
        ),
        policy: CLOSED_CREATE,
        view: CUSTOM_FORMATS,
    };

    async fn call(
        client: &SonarrClient,
        resource: CustomFormatResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.custom_formats().create(resource).await
    }
}

/// Replaces a custom format.
pub struct Update;

impl Operation for Update {
    type Params = CustomFormatResource;
    type Output = CustomFormatResource;
    const SPEC: Spec = spec! {
        cli: (
            "custom-formats",
            "update",
            "Replace a custom format from a complete JSON object (id read from the body)"
        ),
        mcp: (
            "sonarr_update_custom_format",
            "Update custom format",
            "Replace a custom format with a whole `resource`, as sonarr_get_custom_format returns it, edited"
        ),
        policy: CLOSED_UPDATE,
        view: CUSTOM_FORMATS,
    };

    async fn call(
        client: &SonarrClient,
        resource: CustomFormatResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.custom_formats().update(resource).await
    }
}

/// Deletes a custom format.
pub struct Delete;

impl Operation for Delete {
    type Params = CustomFormatId;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("custom-formats", "delete", "Delete a custom format by id"),
        mcp: (
            "sonarr_delete_custom_format",
            "Delete custom format",
            "Delete a custom format by id"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(client: &SonarrClient, id: CustomFormatId) -> sonarr_core::Result<Self::Output> {
        client.custom_formats().delete(id).await
    }
}

/// Sets whether several custom formats are included when renaming.
pub struct BulkEdit;

impl Operation for BulkEdit {
    type Params = IncludeWhenRenaming;
    type Output = Vec<CustomFormatResource>;
    const SPEC: Spec = spec! {
        cli: (
            "custom-formats",
            "bulk-edit",
            "Set \"include custom format when renaming\" on several custom formats"
        ),
        mcp: (
            "sonarr_bulk_edit_custom_formats",
            "Bulk edit custom formats",
            "Set include_custom_format_when_renaming on several custom formats by id; returns the updated custom formats"
        ),
        policy: CLOSED_UPDATE,
        view: CUSTOM_FORMATS,
    };

    async fn call(
        client: &SonarrClient,
        edit: IncludeWhenRenaming,
    ) -> sonarr_core::Result<Self::Output> {
        client
            .custom_formats()
            .bulk_edit(edit.ids, edit.include)
            .await
    }
}

/// Deletes several custom formats.
pub struct BulkDelete;

impl Operation for BulkDelete {
    type Params = Vec<CustomFormatId>;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("custom-formats", "bulk-delete", "Delete several custom formats by id"),
        mcp: (
            "sonarr_bulk_delete_custom_formats",
            "Bulk delete custom formats",
            "Bulk-delete custom formats by id"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(
        client: &SonarrClient,
        ids: Vec<CustomFormatId>,
    ) -> sonarr_core::Result<Self::Output> {
        client.custom_formats().bulk_delete(ids).await
    }
}

/// Whether several custom formats are included in renamed file names.
#[derive(Clone, Debug)]
pub struct IncludeWhenRenaming {
    /// The custom formats to edit.
    pub ids: Vec<CustomFormatId>,
    /// Whether their names are included when renaming.
    pub include: bool,
}
