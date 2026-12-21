//! The provider tools: one per shared operation, keyed by provider kind.

use schemars::JsonSchema;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use sonarr_core::client::providers::{DownloadClient, ImportList, Indexer, ProviderTestAllResult};
use sonarr_core::models::{
    ApplyTags, DownloadClientBulkResource, DownloadClientId, DownloadClientResource, ForceSave,
    ForceTest, ImportListBulkResource, ImportListId, ImportListResource, IndexerBulkResource,
    IndexerId, IndexerResource, MetadataId, MetadataResource, NotificationId, NotificationResource,
    QualityProfileId, TagId,
};
use sonarr_core::requests::{Ids, ProviderBulkEdit, TagEdit};

use crate::mcp::input;
use crate::mcp::params::{self, decode_object};
use crate::mcp::summaries::{
    ProviderSchemaSummary, ProviderSummary, ProviderTestAllSummary, ProviderTestSummary,
};
use crate::mcp::{
    BulkProviderKindArg, Invalid, Items, McpOperation, Projection, ProviderKindArg, Receipt, Record,
};
use crate::ops::providers::{AnyBulkKind, AnyKind, BulkKinded, Kinded, any};

/// One provider of any kind.
type AnyProvider = Kinded<
    IndexerResource,
    DownloadClientResource,
    ImportListResource,
    NotificationResource,
    MetadataResource,
>;

/// One provider list of any kind.
type AnyProviders = Kinded<
    Vec<IndexerResource>,
    Vec<DownloadClientResource>,
    Vec<ImportListResource>,
    Vec<NotificationResource>,
    Vec<MetadataResource>,
>;

/// Each provider of a list, with its kind.
fn each(providers: AnyProviders) -> Vec<AnyProvider> {
    match providers {
        Kinded::Indexer(list) => list.into_iter().map(Kinded::Indexer).collect(),
        Kinded::DownloadClient(list) => list.into_iter().map(Kinded::DownloadClient).collect(),
        Kinded::ImportList(list) => list.into_iter().map(Kinded::ImportList).collect(),
        Kinded::Notification(list) => list.into_iter().map(Kinded::Notification).collect(),
        Kinded::Metadata(list) => list.into_iter().map(Kinded::Metadata).collect(),
    }
}

impl From<AnyProvider> for ProviderSummary {
    fn from(provider: AnyProvider) -> Self {
        match provider {
            Kinded::Indexer(provider) => provider.into(),
            Kinded::DownloadClient(provider) => provider.into(),
            Kinded::ImportList(provider) => provider.into(),
            Kinded::Notification(provider) => provider.into(),
            Kinded::Metadata(provider) => provider.into(),
        }
    }
}

impl From<AnyProvider> for ProviderSchemaSummary {
    fn from(provider: AnyProvider) -> Self {
        match provider {
            Kinded::Indexer(provider) => provider.into(),
            Kinded::DownloadClient(provider) => provider.into(),
            Kinded::ImportList(provider) => provider.into(),
            Kinded::Notification(provider) => provider.into(),
            Kinded::Metadata(provider) => provider.into(),
        }
    }
}

/// The same value for whichever kind `kind` names.
fn kinded<T>(kind: ProviderKindArg, value: T) -> Kinded<T, T, T, T, T> {
    match kind {
        ProviderKindArg::Indexer => Kinded::Indexer(value),
        ProviderKindArg::DownloadClient => Kinded::DownloadClient(value),
        ProviderKindArg::ImportList => Kinded::ImportList(value),
        ProviderKindArg::Notification => Kinded::Notification(value),
        ProviderKindArg::Metadata => Kinded::Metadata(value),
    }
}

type AnyId = Kinded<IndexerId, DownloadClientId, ImportListId, NotificationId, MetadataId>;

/// The id `id` as the id type of `kind`.
fn kind_id(kind: ProviderKindArg, id: i32) -> Result<AnyId, Invalid> {
    let positive = |_refused| Invalid::new("id must be a positive integer");
    Ok(match kind {
        ProviderKindArg::Indexer => Kinded::Indexer(id.try_into().map_err(positive)?),
        ProviderKindArg::DownloadClient => Kinded::DownloadClient(id.try_into().map_err(positive)?),
        ProviderKindArg::ImportList => Kinded::ImportList(id.try_into().map_err(positive)?),
        ProviderKindArg::Notification => Kinded::Notification(id.try_into().map_err(positive)?),
        ProviderKindArg::Metadata => Kinded::Metadata(id.try_into().map_err(positive)?),
    })
}

/// Arguments of a provider tool that lists one kind.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KindArgs {
    /// The provider kind.
    pub kind: ProviderKindArg,
    /// Return whole providers instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

impl McpOperation for AnyKind<any::List> {
    type Args = KindArgs;
    type Shape = bool;
    type Result = Items<Projection<ProviderSummary, AnyProvider>>;

    fn params(args: KindArgs) -> Result<(Self::Params, bool), Invalid> {
        Ok((kinded(args.kind, ()), args.verbose))
    }

    fn result(output: AnyProviders, verbose: bool) -> Self::Result {
        Items::project(each(output), verbose)
    }
}

/// Arguments of a provider tool that targets one provider.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KindIdArgs {
    /// The provider kind.
    pub kind: ProviderKindArg,
    /// The provider's id.
    #[schemars(range(min = 1))]
    #[serde(deserialize_with = "params::positive")]
    pub id: i32,
}

impl McpOperation for AnyKind<any::Get> {
    type Args = KindIdArgs;
    type Shape = ();
    type Result = Record<AnyProvider, ProviderSummary>;

    fn params(args: KindIdArgs) -> Result<(AnyId, ()), Invalid> {
        Ok((kind_id(args.kind, args.id)?, ()))
    }

    fn result(output: AnyProvider, (): ()) -> Self::Result {
        Record::new(output)
    }
}

impl McpOperation for AnyKind<any::Delete> {
    type Args = KindIdArgs;
    type Shape = i32;
    type Result = Receipt;

    fn params(args: KindIdArgs) -> Result<(AnyId, i32), Invalid> {
        Ok((kind_id(args.kind, args.id)?, args.id))
    }

    fn result(_output: Self::Output, id: i32) -> Receipt {
        Receipt::ids([id])
    }
}

impl McpOperation for AnyKind<any::Test> {
    type Args = KindIdArgs;
    type Shape = ();
    type Result = Record<Self::Output, ProviderTestSummary>;

    fn params(args: KindIdArgs) -> Result<(Self::Params, ()), Invalid> {
        let params = match kind_id(args.kind, args.id)? {
            Kinded::Indexer(id) => Kinded::Indexer((id, ForceTest::No)),
            Kinded::DownloadClient(id) => Kinded::DownloadClient((id, ForceTest::No)),
            Kinded::ImportList(id) => Kinded::ImportList((id, ForceTest::No)),
            Kinded::Notification(id) => Kinded::Notification((id, ForceTest::No)),
            Kinded::Metadata(id) => Kinded::Metadata((id, ForceTest::No)),
        };
        Ok((params, ()))
    }

    fn result(output: Self::Output, (): ()) -> Self::Result {
        Record::new(output)
    }
}

/// Arguments of `sonarr_test_all_providers`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TestAllArgs {
    /// The provider kind.
    pub kind: ProviderKindArg,
}

/// One provider's test result, of any kind.
type AnyTestAll = Kinded<
    ProviderTestAllResult<IndexerId>,
    ProviderTestAllResult<DownloadClientId>,
    ProviderTestAllResult<ImportListId>,
    ProviderTestAllResult<NotificationId>,
    ProviderTestAllResult<MetadataId>,
>;

impl McpOperation for AnyKind<any::TestAll> {
    type Args = TestAllArgs;
    type Shape = ();
    type Result = Items<Record<AnyTestAll, ProviderTestAllSummary>>;

    fn params(args: TestAllArgs) -> Result<(Self::Params, ()), Invalid> {
        Ok((kinded(args.kind, ()), ()))
    }

    fn result(output: Self::Output, (): ()) -> Self::Result {
        let results: Vec<AnyTestAll> = match output {
            Kinded::Indexer(list) => list.into_iter().map(Kinded::Indexer).collect(),
            Kinded::DownloadClient(list) => list.into_iter().map(Kinded::DownloadClient).collect(),
            Kinded::ImportList(list) => list.into_iter().map(Kinded::ImportList).collect(),
            Kinded::Notification(list) => list.into_iter().map(Kinded::Notification).collect(),
            Kinded::Metadata(list) => list.into_iter().map(Kinded::Metadata).collect(),
        };
        results
            .into_iter()
            .map(Record::new)
            .collect::<Vec<_>>()
            .into()
    }
}

/// Arguments of `sonarr_get_provider_schema`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SchemaArgs {
    /// The provider kind.
    pub kind: ProviderKindArg,
    /// One implementation, matched case-insensitively, to return as its
    /// whole template; an unknown one is refused.
    #[serde(default)]
    pub implementation: Option<String>,
}

impl McpOperation for AnyKind<any::Schema> {
    type Args = SchemaArgs;
    type Shape = bool;
    type Result = Items<Projection<ProviderSchemaSummary, AnyProvider>>;

    fn params(args: SchemaArgs) -> Result<(Self::Params, bool), Invalid> {
        let whole = args.implementation.is_some();
        Ok((kinded(args.kind, args.implementation), whole))
    }

    fn result(output: AnyProviders, whole: bool) -> Self::Result {
        Items::project(each(output), whole)
    }
}

/// Arguments of `sonarr_create_provider` and `sonarr_update_provider`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WriteArgs {
    /// The provider kind.
    pub kind: ProviderKindArg,
    /// The whole provider: a template from `sonarr_get_provider_schema` for
    /// a create, or the provider from `sonarr_get_provider`, edited and
    /// keeping its `id`, for an update.
    pub resource: Value,
    /// Save even when Sonarr's validation warns or the connection test
    /// fails.
    #[serde(default)]
    pub force_save: ForceSave,
}

type AnyWrite = Kinded<
    (IndexerResource, ForceSave),
    (DownloadClientResource, ForceSave),
    (ImportListResource, ForceSave),
    (NotificationResource, ForceSave),
    (MetadataResource, ForceSave),
>;

fn resource<T: DeserializeOwned>(value: Value, what: &str) -> Result<T, Invalid> {
    decode_object(value, "resource", what)
}

fn write(args: WriteArgs) -> Result<AnyWrite, Invalid> {
    let force = args.force_save;
    let value = args.resource;
    Ok(match args.kind {
        ProviderKindArg::Indexer => Kinded::Indexer((resource(value, "indexer")?, force)),
        ProviderKindArg::DownloadClient => {
            Kinded::DownloadClient((resource(value, "download client")?, force))
        }
        ProviderKindArg::ImportList => Kinded::ImportList((resource(value, "import list")?, force)),
        ProviderKindArg::Notification => {
            Kinded::Notification((resource(value, "notification")?, force))
        }
        ProviderKindArg::Metadata => {
            Kinded::Metadata((resource(value, "metadata consumer")?, force))
        }
    })
}

impl McpOperation for AnyKind<any::Create> {
    type Args = WriteArgs;
    type Shape = ();
    type Result = Record<AnyProvider, ProviderSummary>;

    fn params(args: WriteArgs) -> Result<(AnyWrite, ()), Invalid> {
        Ok((write(args)?, ()))
    }

    fn result(output: AnyProvider, (): ()) -> Self::Result {
        Record::new(output)
    }
}

impl McpOperation for AnyKind<any::Update> {
    type Args = WriteArgs;
    type Shape = ();
    type Result = Record<AnyProvider, ProviderSummary>;

    fn params(args: WriteArgs) -> Result<(AnyWrite, ()), Invalid> {
        Ok((write(args)?, ()))
    }

    fn result(output: AnyProvider, (): ()) -> Self::Result {
        Record::new(output)
    }
}

/// Arguments of `sonarr_bulk_edit_providers`. Each setting names the kinds
/// it applies to; any other kind refuses it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BulkEditArgs {
    /// The provider kind.
    pub kind: BulkProviderKindArg,
    /// Ids of the providers to edit; at least one.
    #[schemars(length(min = 1))]
    #[serde(deserialize_with = "params::positives")]
    pub ids: Vec<i32>,
    /// Indexers: use them for RSS sync.
    #[serde(default)]
    pub enable_rss: Option<bool>,
    /// Indexers: use them for automatic searches.
    #[serde(default)]
    pub enable_automatic_search: Option<bool>,
    /// Indexers: use them for interactive searches.
    #[serde(default)]
    pub enable_interactive_search: Option<bool>,
    /// Indexers and download clients: priority, lower preferred.
    #[serde(default)]
    pub priority: Option<i32>,
    /// Download clients: enable them.
    #[serde(default)]
    pub enable: Option<bool>,
    /// Download clients: remove completed downloads after import.
    #[serde(default)]
    pub remove_completed_downloads: Option<bool>,
    /// Download clients: remove failed downloads.
    #[serde(default)]
    pub remove_failed_downloads: Option<bool>,
    /// Import lists: add their series automatically.
    #[serde(default)]
    pub enable_automatic_add: Option<bool>,
    /// Import lists: root folder path for their series.
    #[serde(default)]
    pub root_folder_path: Option<String>,
    /// Import lists: quality profile for their series.
    #[serde(default)]
    pub quality_profile_id: Option<QualityProfileId>,
    /// Tags to apply, together with `apply_tags`.
    #[serde(default)]
    pub tags: Option<Vec<TagId>>,
    /// How to apply `tags`, together with `tags`.
    #[serde(default, deserialize_with = "input::option")]
    pub apply_tags: Option<ApplyTags>,
}

/// Refuses the settings of `args` that `kind` does not have.
fn only_for(kind: &str, settings: &[(&str, bool)]) -> Result<(), Invalid> {
    match settings.iter().find(|(_, set)| *set) {
        Some((name, _)) => Err(Invalid(format!("{name} does not apply to {kind}"))),
        None => Ok(()),
    }
}

/// The ids `ids` as the id type `T`, refusing an empty list.
fn bulk_ids<T: TryFrom<i32>>(ids: Vec<i32>) -> Result<Ids<T>, Invalid> {
    let ids = ids
        .into_iter()
        .map(|id| T::try_from(id).map_err(|_refused| Invalid::new("ids must be positive integers")))
        .collect::<Result<Vec<T>, Invalid>>()?;
    Ok(Ids::new("ids", ids)?)
}

type AnyBulkEdit = BulkKinded<
    ProviderBulkEdit<Indexer>,
    ProviderBulkEdit<DownloadClient>,
    ProviderBulkEdit<ImportList>,
>;

fn bulk_edit(args: BulkEditArgs) -> Result<AnyBulkEdit, Invalid> {
    let tags = TagEdit::new(args.tags, args.apply_tags)?;
    let indexer = [
        ("enable_rss", args.enable_rss.is_some()),
        (
            "enable_automatic_search",
            args.enable_automatic_search.is_some(),
        ),
        (
            "enable_interactive_search",
            args.enable_interactive_search.is_some(),
        ),
    ];
    let download_client = [
        ("enable", args.enable.is_some()),
        (
            "remove_completed_downloads",
            args.remove_completed_downloads.is_some(),
        ),
        (
            "remove_failed_downloads",
            args.remove_failed_downloads.is_some(),
        ),
    ];
    let import_list = [
        ("enable_automatic_add", args.enable_automatic_add.is_some()),
        ("root_folder_path", args.root_folder_path.is_some()),
        ("quality_profile_id", args.quality_profile_id.is_some()),
    ];
    let priority = [("priority", args.priority.is_some())];
    Ok(match args.kind {
        BulkProviderKindArg::Indexer => {
            only_for("indexers", &download_client)?;
            only_for("indexers", &import_list)?;
            let fields = IndexerBulkResource {
                enable_rss: args.enable_rss,
                enable_automatic_search: args.enable_automatic_search,
                enable_interactive_search: args.enable_interactive_search,
                priority: args.priority,
                ..IndexerBulkResource::default()
            };
            BulkKinded::Indexer(ProviderBulkEdit::new(bulk_ids(args.ids)?, tags, fields)?)
        }
        BulkProviderKindArg::DownloadClient => {
            only_for("download clients", &indexer)?;
            only_for("download clients", &import_list)?;
            let fields = DownloadClientBulkResource {
                enable: args.enable,
                priority: args.priority,
                remove_completed_downloads: args.remove_completed_downloads,
                remove_failed_downloads: args.remove_failed_downloads,
                ..DownloadClientBulkResource::default()
            };
            BulkKinded::DownloadClient(ProviderBulkEdit::new(bulk_ids(args.ids)?, tags, fields)?)
        }
        BulkProviderKindArg::ImportList => {
            only_for("import lists", &indexer)?;
            only_for("import lists", &download_client)?;
            only_for("import lists", &priority)?;
            let fields = ImportListBulkResource {
                enable_automatic_add: args.enable_automatic_add,
                root_folder_path: args.root_folder_path,
                quality_profile_id: args.quality_profile_id,
                ..ImportListBulkResource::default()
            };
            BulkKinded::ImportList(ProviderBulkEdit::new(bulk_ids(args.ids)?, tags, fields)?)
        }
    })
}

impl McpOperation for AnyBulkKind<any::BulkEdit> {
    type Args = BulkEditArgs;
    type Shape = ();
    type Result = Items<ProviderSummary>;

    fn params(args: BulkEditArgs) -> Result<(AnyBulkEdit, ()), Invalid> {
        Ok((bulk_edit(args)?, ()))
    }

    fn result(output: Self::Output, (): ()) -> Self::Result {
        let summaries: Vec<ProviderSummary> = match output {
            BulkKinded::Indexer(list) => list.into_iter().map(Into::into).collect(),
            BulkKinded::DownloadClient(list) => list.into_iter().map(Into::into).collect(),
            BulkKinded::ImportList(list) => list.into_iter().map(Into::into).collect(),
        };
        summaries.into()
    }
}

/// Arguments of `sonarr_bulk_delete_providers`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BulkDeleteArgs {
    /// The provider kind.
    pub kind: BulkProviderKindArg,
    /// Ids of the providers to delete; at least one.
    #[schemars(length(min = 1))]
    #[serde(deserialize_with = "params::positives")]
    pub ids: Vec<i32>,
}

impl McpOperation for AnyBulkKind<any::BulkDelete> {
    type Args = BulkDeleteArgs;
    type Shape = Vec<i32>;
    type Result = Receipt;

    fn params(args: BulkDeleteArgs) -> Result<(Self::Params, Vec<i32>), Invalid> {
        let receipt = args.ids.clone();
        let params = match args.kind {
            BulkProviderKindArg::Indexer => BulkKinded::Indexer(bulk_ids(args.ids)?.into_vec()),
            BulkProviderKindArg::DownloadClient => {
                BulkKinded::DownloadClient(bulk_ids(args.ids)?.into_vec())
            }
            BulkProviderKindArg::ImportList => {
                BulkKinded::ImportList(bulk_ids(args.ids)?.into_vec())
            }
        };
        Ok((params, receipt))
    }

    fn result(_output: Self::Output, ids: Vec<i32>) -> Receipt {
        Receipt::ids(ids)
    }
}
