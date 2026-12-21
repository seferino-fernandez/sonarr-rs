//! Profiles, root folders, tags, custom formats, auto tagging, exclusions,
//! remote path mappings and quality definitions.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use sonarr_core::models::{
    CustomFormatId, CustomFormatResource, DelayProfileId, DelayProfileResource,
    ImportListExclusionId, ImportListExclusionResource, QualityDefinitionResource,
    RemotePathMappingId, RemotePathMappingResource, RootFolderResource, SortDirection, TagId,
    TagResource, UnknownFields,
};

use crate::mcp::input;
use crate::mcp::paging::paging;
use crate::mcp::params::{decode_objects, ids};
use crate::mcp::summaries::{
    AutoTaggingSpecificationSummary, AutoTaggingSummary, CustomFormatSummary, DelayProfileSummary,
    ExclusionSummary, LanguageProfileSummary, QualityDefinitionLimitsSummary,
    QualityDefinitionSummary, QualityProfileSummary, ReleaseProfileSummary,
    RemotePathMappingSummary, RootFolderSummary, TagDetailsSummary, TagSummary,
};
use crate::mcp::{
    Invalid, Items, McpOperation, NoArgs, Page, PageSize, Projection, Receipt, Record,
    ResourceParams,
};
use crate::ops::{
    auto_tagging, custom_formats, delay_profiles, import_list_exclusions, language_profiles,
    quality_definitions, quality_profiles, release_profiles, remote_path_mappings, root_folders,
    tags,
};

list_face!(
    quality_profiles::List => QualityProfileSummary,
    language_profiles::List => LanguageProfileSummary,
    root_folders::List => RootFolderSummary,
    tags::List => TagSummary,
    tags::Details => TagDetailsSummary,
    custom_formats::List => CustomFormatSummary,
    auto_tagging::List => AutoTaggingSummary,
    auto_tagging::Schema => AutoTaggingSpecificationSummary,
    remote_path_mappings::List => RemotePathMappingSummary,
    delay_profiles::List => DelayProfileSummary,
    release_profiles::List => ReleaseProfileSummary,
    quality_definitions::List => QualityDefinitionSummary,
);
get_face!(
    quality_profiles::Get => QualityProfileSummary,
    root_folders::Get => RootFolderSummary,
    tags::Get => TagSummary,
    tags::Detail => TagDetailsSummary,
    custom_formats::Get => CustomFormatSummary,
    auto_tagging::Get => AutoTaggingSummary,
    import_list_exclusions::Get => ExclusionSummary,
    remote_path_mappings::Get => RemotePathMappingSummary,
    delay_profiles::Get => DelayProfileSummary,
    release_profiles::Get => ReleaseProfileSummary,
    quality_definitions::Get => QualityDefinitionSummary,
);
record_face!(
    quality_profiles::Schema => QualityProfileSummary,
    quality_definitions::Limits => QualityDefinitionLimitsSummary,
);
resource_face!(
    quality_profiles::Create => QualityProfileSummary, "quality profile",
    quality_profiles::Update => QualityProfileSummary, "quality profile",
    custom_formats::Create => CustomFormatSummary, "custom format",
    custom_formats::Update => CustomFormatSummary, "custom format",
    auto_tagging::Create => AutoTaggingSummary, "auto-tagging rule",
    auto_tagging::Update => AutoTaggingSummary, "auto-tagging rule",
    import_list_exclusions::Create => ExclusionSummary, "import list exclusion",
    import_list_exclusions::Update => ExclusionSummary, "import list exclusion",
    delay_profiles::Create => DelayProfileSummary, "delay profile",
    delay_profiles::Update => DelayProfileSummary, "delay profile",
    release_profiles::Create => ReleaseProfileSummary, "release profile",
    release_profiles::Update => ReleaseProfileSummary, "release profile",
    quality_definitions::Update => QualityDefinitionSummary, "quality definition",
);
by_id_face!(
    quality_profiles::Delete,
    root_folders::Delete,
    tags::Delete,
    custom_formats::Delete,
    auto_tagging::Delete,
    import_list_exclusions::Delete,
    remote_path_mappings::Delete,
    delay_profiles::Delete,
    release_profiles::Delete,
);

/// Arguments of `sonarr_add_root_folder`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RootFolderArgs {
    /// Absolute path on the Sonarr host.
    #[schemars(length(min = 1))]
    pub path: String,
}

impl McpOperation for root_folders::Create {
    type Args = RootFolderArgs;
    type Shape = ();
    type Result = Record<RootFolderResource, RootFolderSummary>;

    fn params(args: RootFolderArgs) -> Result<(RootFolderResource, ()), Invalid> {
        let folder = RootFolderResource {
            path: Some(args.path),
            ..RootFolderResource::default()
        };
        Ok((folder, ()))
    }

    fn result(output: RootFolderResource, (): ()) -> Self::Result {
        Record::new(output)
    }
}

/// Arguments of `sonarr_add_tag`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TagArgs {
    /// The tag's label.
    #[schemars(length(min = 1))]
    pub label: String,
}

impl McpOperation for tags::Create {
    type Args = TagArgs;
    type Shape = ();
    type Result = Record<TagResource, TagSummary>;

    fn params(args: TagArgs) -> Result<(TagResource, ()), Invalid> {
        let tag = TagResource {
            id: None,
            label: Some(args.label),
            extra: UnknownFields::default(),
        };
        Ok((tag, ()))
    }

    fn result(output: TagResource, (): ()) -> Self::Result {
        Record::new(output)
    }
}

/// Arguments of `sonarr_update_tag`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TagUpdateArgs {
    /// The tag's id.
    pub id: TagId,
    /// The tag's new label.
    #[schemars(length(min = 1))]
    pub label: String,
}

impl McpOperation for tags::Update {
    type Args = TagUpdateArgs;
    type Shape = ();
    type Result = Record<TagResource, TagSummary>;

    fn params(args: TagUpdateArgs) -> Result<(TagResource, ()), Invalid> {
        let tag = TagResource {
            id: Some(args.id),
            label: Some(args.label),
            extra: UnknownFields::default(),
        };
        Ok((tag, ()))
    }

    fn result(output: TagResource, (): ()) -> Self::Result {
        Record::new(output)
    }
}

impl McpOperation for custom_formats::Schema {
    type Args = NoArgs;
    type Shape = ();
    type Result = Items<Value>;

    fn params(_args: NoArgs) -> Result<((), ()), Invalid> {
        Ok(((), ()))
    }

    fn result(output: Value, (): ()) -> Items<Value> {
        match output {
            Value::Array(items) => items.into(),
            other @ (Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Object(_)) => vec![other].into(),
        }
    }
}

/// Arguments of `sonarr_bulk_edit_custom_formats`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CustomFormatBulkEditArgs {
    /// Ids of the custom formats to edit; at least one.
    #[schemars(length(min = 1))]
    pub ids: Vec<CustomFormatId>,
    /// Include the custom formats' names in renamed files.
    pub include_custom_format_when_renaming: bool,
}

impl McpOperation for custom_formats::BulkEdit {
    type Args = CustomFormatBulkEditArgs;
    type Shape = ();
    type Result = Items<CustomFormatSummary>;

    fn params(
        args: CustomFormatBulkEditArgs,
    ) -> Result<(custom_formats::IncludeWhenRenaming, ()), Invalid> {
        let edit = custom_formats::IncludeWhenRenaming {
            ids: ids("ids", args.ids)?,
            include: args.include_custom_format_when_renaming,
        };
        Ok((edit, ()))
    }

    fn result(output: Vec<CustomFormatResource>, (): ()) -> Self::Result {
        output
            .into_iter()
            .map(Into::into)
            .collect::<Vec<_>>()
            .into()
    }
}

ids_args!(CustomFormatIds, CustomFormatId, "custom formats");
ids_args!(
    ExclusionIds,
    ImportListExclusionId,
    "import list exclusions"
);

/// Implements the MCP face of bulk deletes by id.
macro_rules! bulk_delete_face {
    ($($operation:ty => $args:ty, $id:ty),+ $(,)?) => {$(
        impl McpOperation for $operation {
            type Args = $args;
            type Shape = Vec<$id>;
            type Result = Receipt;

            fn params(args: $args) -> Result<(Vec<$id>, Vec<$id>), Invalid> {
                let ids = ids("ids", args.ids)?;
                Ok((ids.clone(), ids))
            }

            fn result((): (), ids: Vec<$id>) -> Receipt {
                Receipt::ids(ids)
            }
        }
    )+};
}

bulk_delete_face!(
    custom_formats::BulkDelete => CustomFormatIds, CustomFormatId,
    import_list_exclusions::BulkDelete => ExclusionIds, ImportListExclusionId,
);

/// Arguments of `sonarr_list_exclusions`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExclusionListArgs {
    /// One-based page number.
    #[serde(default)]
    pub page: Page,
    /// Exclusions per page.
    #[serde(default)]
    pub page_size: PageSize,
    /// Sort key, such as `title`.
    #[serde(default)]
    pub sort_key: Option<String>,
    /// Sort direction.
    #[serde(default, deserialize_with = "input::option")]
    pub sort_direction: Option<SortDirection>,
    /// Return whole exclusions instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

impl McpOperation for import_list_exclusions::List {
    type Args = ExclusionListArgs;
    type Shape = bool;
    type Result = Items<Projection<ExclusionSummary, ImportListExclusionResource>>;

    fn params(args: ExclusionListArgs) -> Result<(sonarr_core::requests::Paging, bool), Invalid> {
        let paging = paging(
            args.page,
            args.page_size,
            args.sort_key,
            args.sort_direction,
        );
        Ok((paging, args.verbose))
    }

    fn result(output: Self::Output, verbose: bool) -> Self::Result {
        Items::project(output.records.unwrap_or_default(), verbose).paged(
            output.page,
            output.page_size,
            output.total_records,
        )
    }
}

/// Arguments of `sonarr_add_remote_path_mapping`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemotePathMappingArgs {
    /// The download-client host the mapping applies to.
    pub host: String,
    /// The path as the download client reports it.
    pub remote_path: String,
    /// The same path as Sonarr sees it.
    pub local_path: String,
}

impl McpOperation for remote_path_mappings::Create {
    type Args = RemotePathMappingArgs;
    type Shape = ();
    type Result = Record<RemotePathMappingResource, RemotePathMappingSummary>;

    fn params(args: RemotePathMappingArgs) -> Result<(RemotePathMappingResource, ()), Invalid> {
        let mapping = RemotePathMappingResource {
            id: None,
            host: Some(args.host),
            remote_path: Some(args.remote_path),
            local_path: Some(args.local_path),
            extra: UnknownFields::default(),
        };
        Ok((mapping, ()))
    }

    fn result(output: RemotePathMappingResource, (): ()) -> Self::Result {
        Record::new(output)
    }
}

/// Arguments of `sonarr_update_remote_path_mapping`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemotePathMappingUpdateArgs {
    /// The mapping's id.
    pub id: RemotePathMappingId,
    /// The download-client host the mapping applies to.
    pub host: String,
    /// The path as the download client reports it.
    pub remote_path: String,
    /// The same path as Sonarr sees it.
    pub local_path: String,
}

impl McpOperation for remote_path_mappings::Update {
    type Args = RemotePathMappingUpdateArgs;
    type Shape = ();
    type Result = Record<RemotePathMappingResource, RemotePathMappingSummary>;

    fn params(
        args: RemotePathMappingUpdateArgs,
    ) -> Result<(RemotePathMappingResource, ()), Invalid> {
        let mapping = RemotePathMappingResource {
            id: Some(args.id),
            host: Some(args.host),
            remote_path: Some(args.remote_path),
            local_path: Some(args.local_path),
            extra: UnknownFields::default(),
        };
        Ok((mapping, ()))
    }

    fn result(output: RemotePathMappingResource, (): ()) -> Self::Result {
        Record::new(output)
    }
}

/// Arguments of `sonarr_reorder_delay_profile`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReorderArgs {
    /// The delay profile to move.
    pub id: DelayProfileId,
    /// The profile to place it after; first when omitted.
    #[serde(default)]
    pub after: Option<DelayProfileId>,
}

impl McpOperation for delay_profiles::Reorder {
    type Args = ReorderArgs;
    type Shape = ();
    type Result = Items<DelayProfileSummary>;

    fn params(args: ReorderArgs) -> Result<(delay_profiles::ReorderParams, ()), Invalid> {
        let params = delay_profiles::ReorderParams {
            id: args.id,
            after: args.after,
        };
        Ok((params, ()))
    }

    fn result(output: Vec<DelayProfileResource>, (): ()) -> Self::Result {
        output
            .into_iter()
            .map(Into::into)
            .collect::<Vec<_>>()
            .into()
    }
}

impl McpOperation for quality_definitions::BulkUpdate {
    type Args = ResourceParams;
    type Shape = ();
    type Result = Items<QualityDefinitionSummary>;

    fn params(args: ResourceParams) -> Result<(Vec<QualityDefinitionResource>, ()), Invalid> {
        Ok((
            decode_objects(args.resource, "resource", "quality definition")?,
            (),
        ))
    }

    fn result(output: Vec<QualityDefinitionResource>, (): ()) -> Self::Result {
        output
            .into_iter()
            .map(Into::into)
            .collect::<Vec<_>>()
            .into()
    }
}
