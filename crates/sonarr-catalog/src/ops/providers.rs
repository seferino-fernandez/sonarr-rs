//! Providers: indexers, download clients, import lists, notifications and
//! metadata. Every kind shares one generic operation set; indexers, download
//! clients and import lists add the bulk operations.

use std::marker::PhantomData;

use serde::{Serialize, Serializer};
use sonarr_core::SonarrClient;
use sonarr_core::client::providers::{
    BulkProviderKind, DownloadClient, ImportList, Indexer, Metadata, Notification, ProviderKind,
    ProviderResource, ProviderTestAllResult, ProviderTestResult,
};
use sonarr_core::models::{ForceSave, ForceTest};
use sonarr_core::requests::ProviderBulkEdit;

use crate::{Adapters, Operation, Policy, Spec, views};

/// How the adapters present one provider kind's shared operations.
#[derive(Clone, Copy, Debug)]
pub struct Faces {
    /// Lists the configured providers.
    pub list: Adapters,
    /// Shows one provider.
    pub get: Adapters,
    /// Lists the implementation templates.
    pub schema: Adapters,
    /// Creates a provider.
    pub create: Adapters,
    /// Replaces a provider.
    pub update: Adapters,
    /// Tests one provider.
    pub test: Adapters,
    /// Tests every provider.
    pub test_all: Adapters,
    /// Deletes a provider.
    pub delete: Adapters,
}

/// How the adapters present one provider kind's bulk operations.
#[derive(Clone, Copy, Debug)]
pub struct BulkFaces {
    /// Edits several providers.
    pub bulk_edit: Adapters,
    /// Deletes several providers.
    pub bulk_delete: Adapters,
}

/// A provider kind the catalogue exposes.
pub trait Family: ProviderKind + 'static {
    /// The faces of the shared operations.
    const FACES: Faces;
}

/// A provider kind with bulk edit and bulk delete.
pub trait BulkFamily: Family + BulkProviderKind<BulkEdit: Send + Sync> {
    /// The faces of the bulk operations.
    const BULK_FACES: BulkFaces;
}

/// Lists the configured providers of kind `K`.
pub struct List<K>(PhantomData<fn() -> K>);

impl<K: Family> Operation for List<K> {
    type Params = ();
    type Output = Vec<K::Resource>;
    const SPEC: Spec = spec(K::FACES.list, Policy::READ);

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.providers::<K>().list().await
    }
}

/// Shows one provider of kind `K`.
pub struct Get<K>(PhantomData<fn() -> K>);

impl<K: Family> Operation for Get<K> {
    type Params = K::Id;
    type Output = K::Resource;
    const SPEC: Spec = spec(K::FACES.get, Policy::READ);

    async fn call(client: &SonarrClient, id: K::Id) -> sonarr_core::Result<K::Resource> {
        client.providers::<K>().get(id).await
    }
}

/// Lists the implementation templates of kind `K`, or only the one whose
/// implementation matches the name given, ignoring case.
pub struct Schema<K>(PhantomData<fn() -> K>);

impl<K: Family> Operation for Schema<K> {
    type Params = Option<String>;
    type Output = Vec<K::Resource>;
    const SPEC: Spec = Spec {
        view: views::PROVIDER_SCHEMA,
        ..spec(K::FACES.schema, Policy::READ)
    };

    async fn call(
        client: &SonarrClient,
        implementation: Option<String>,
    ) -> sonarr_core::Result<Self::Output> {
        let templates = client.providers::<K>().schema().await?;
        let Some(wanted) = implementation else {
            return Ok(templates);
        };
        templates
            .into_iter()
            .find(|template| {
                template
                    .implementation()
                    .is_some_and(|found| found.eq_ignore_ascii_case(&wanted))
            })
            .map(|template| vec![template])
            .ok_or_else(|| sonarr_core::Error::InvalidInput {
                field: "implementation".into(),
                message: format!(
                    "implementation matches no {} template; omit it to list them",
                    K::NOUN
                )
                .into(),
            })
    }
}

/// Creates a provider of kind `K`, saving it even when its test fails if
/// asked to.
pub struct Create<K>(PhantomData<fn() -> K>);

impl<K: Family> Operation for Create<K> {
    type Params = (K::Resource, ForceSave);
    type Output = K::Resource;
    const SPEC: Spec = spec(K::FACES.create, Policy::EXTERNAL_CREATE);

    async fn call(
        client: &SonarrClient,
        (resource, force_save): (K::Resource, ForceSave),
    ) -> sonarr_core::Result<K::Resource> {
        client.providers::<K>().create(resource, force_save).await
    }
}

/// Replaces a provider of kind `K`, saving it even when its test fails if
/// asked to.
pub struct Update<K>(PhantomData<fn() -> K>);

impl<K: Family> Operation for Update<K> {
    type Params = (K::Resource, ForceSave);
    type Output = K::Resource;
    const SPEC: Spec = spec(K::FACES.update, Policy::EXTERNAL_UPDATE);

    async fn call(
        client: &SonarrClient,
        (resource, force_save): (K::Resource, ForceSave),
    ) -> sonarr_core::Result<K::Resource> {
        client.providers::<K>().update(resource, force_save).await
    }
}

/// Tests one saved provider of kind `K`.
pub struct Test<K>(PhantomData<fn() -> K>);

impl<K: Family> Operation for Test<K> {
    type Params = (K::Id, ForceTest);
    type Output = ProviderTestResult;
    const SPEC: Spec = Spec {
        view: views::PROVIDER_TEST,
        ..spec(K::FACES.test, Policy::EXTERNAL_ACTION)
    };

    async fn call(
        client: &SonarrClient,
        (id, force_test): (K::Id, ForceTest),
    ) -> sonarr_core::Result<ProviderTestResult> {
        client.providers::<K>().test(id, force_test).await
    }
}

/// Tests every saved provider of kind `K`.
pub struct TestAll<K>(PhantomData<fn() -> K>);

impl<K: Family> Operation for TestAll<K> {
    type Params = ();
    type Output = Vec<ProviderTestAllResult<K::Id>>;
    const SPEC: Spec = Spec {
        view: views::PROVIDER_TEST_ALL,
        ..spec(K::FACES.test_all, Policy::EXTERNAL_ACTION)
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.providers::<K>().test_all().await
    }
}

/// Deletes a provider of kind `K`.
pub struct Delete<K>(PhantomData<fn() -> K>);

impl<K: Family> Operation for Delete<K> {
    type Params = K::Id;
    type Output = ();
    const SPEC: Spec = Spec {
        view: views::RECEIPT,
        ..spec(K::FACES.delete, Policy::DELETE)
    };

    async fn call(client: &SonarrClient, id: K::Id) -> sonarr_core::Result<()> {
        client.providers::<K>().delete(id).await
    }
}

/// Applies the same edit to several providers of kind `K`.
pub struct BulkEdit<K>(PhantomData<fn() -> K>);

impl<K: BulkFamily> Operation for BulkEdit<K> {
    type Params = ProviderBulkEdit<K>;
    type Output = Vec<K::Resource>;
    const SPEC: Spec = spec(K::BULK_FACES.bulk_edit, Policy::CLOSED_UPDATE);

    async fn call(
        client: &SonarrClient,
        edit: ProviderBulkEdit<K>,
    ) -> sonarr_core::Result<Self::Output> {
        client.providers::<K>().bulk_edit(edit).await
    }
}

/// Deletes several providers of kind `K`.
pub struct BulkDelete<K>(PhantomData<fn() -> K>);

impl<K: BulkFamily> Operation for BulkDelete<K> {
    type Params = Vec<K::Id>;
    type Output = ();
    const SPEC: Spec = Spec {
        view: views::RECEIPT,
        ..spec(K::BULK_FACES.bulk_delete, Policy::DELETE)
    };

    async fn call(client: &SonarrClient, ids: Vec<K::Id>) -> sonarr_core::Result<()> {
        client.providers::<K>().bulk_delete(ids).await
    }
}

const fn spec(adapters: Adapters, policy: Policy) -> Spec {
    Spec {
        adapters,
        policy,
        view: views::PROVIDERS,
        queued: false,
    }
}

impl Family for Indexer {
    const FACES: Faces = Faces {
        list: adapters! {
            cli: ("indexers", "list", "List configured indexers"),
            mcp: none,
        },
        get: adapters! {
            cli: ("indexers", "get", "Show one indexer by id (secret fields redacted)"),
            mcp: none,
        },
        schema: adapters! {
            cli: (
                "indexers",
                "schema",
                "List available indexer implementations; filter for one full template"
            ),
            mcp: none,
        },
        create: adapters! {
            cli: (
                "indexers",
                "create",
                "Create an indexer from a JSON file (or `-` for stdin)",
                long: "Create an indexer from a JSON file (or `-` for stdin).\n\nBuild the JSON from `sonarr indexers schema --implementation <X> --output json` and fill in the real secret values: a field still holding `********` is rejected before any request."
            ),
            mcp: none,
        },
        update: adapters! {
            cli: (
                "indexers",
                "update",
                "Replace an indexer from JSON (must include its id); file or `-` for stdin",
                long: "Replace an indexer from JSON (must include its id); file or `-` for stdin.\n\nEdit the output of `sonarr indexers get --id <ID> --output json` and leave `********` in place to keep the stored secret."
            ),
            mcp: none,
        },
        test: adapters! {
            cli: ("indexers", "test", "Test an existing indexer's configuration by id"),
            mcp: none,
        },
        test_all: adapters! {
            cli: ("indexers", "test-all", "Test every configured indexer"),
            mcp: none,
        },
        delete: adapters! {
            cli: ("indexers", "delete", "Delete an indexer by id"),
            mcp: none,
        },
    };
}

impl BulkFamily for Indexer {
    const BULK_FACES: BulkFaces = BulkFaces {
        bulk_edit: adapters! {
            cli: ("indexers", "bulk-edit", "Apply the same settings to several indexers"),
            mcp: none,
        },
        bulk_delete: adapters! {
            cli: ("indexers", "bulk-delete", "Delete several indexers by id"),
            mcp: none,
        },
    };
}

impl Family for DownloadClient {
    const FACES: Faces = Faces {
        list: adapters! {
            cli: ("download-clients", "list", "List configured download clients"),
            mcp: none,
        },
        get: adapters! {
            cli: ("download-clients", "get", "Show one download client by id (secret fields redacted)"),
            mcp: none,
        },
        schema: adapters! {
            cli: (
                "download-clients",
                "schema",
                "List available download-client implementations; filter for one template"
            ),
            mcp: none,
        },
        create: adapters! {
            cli: (
                "download-clients",
                "create",
                "Create a download client from a JSON file (or `-` for stdin)",
                long: "Create a download client from a JSON file (or `-` for stdin).\n\nBuild the JSON from `sonarr download-clients schema --implementation <X> --output json` and fill in the real secret values: a field still holding `********` is rejected before any request."
            ),
            mcp: none,
        },
        update: adapters! {
            cli: (
                "download-clients",
                "update",
                "Replace a download client from JSON (must include its id); file or `-` for stdin",
                long: "Replace a download client from JSON (must include its id); file or `-` for stdin.\n\nEdit the output of `sonarr download-clients get --id <ID> --output json` and leave `********` in place to keep the stored secret."
            ),
            mcp: none,
        },
        test: adapters! {
            cli: ("download-clients", "test", "Test an existing download client's configuration by id"),
            mcp: none,
        },
        test_all: adapters! {
            cli: ("download-clients", "test-all", "Test every configured download client"),
            mcp: none,
        },
        delete: adapters! {
            cli: ("download-clients", "delete", "Delete a download client by id"),
            mcp: none,
        },
    };
}

impl BulkFamily for DownloadClient {
    const BULK_FACES: BulkFaces = BulkFaces {
        bulk_edit: adapters! {
            cli: ("download-clients", "bulk-edit", "Apply the same settings to several download clients"),
            mcp: none,
        },
        bulk_delete: adapters! {
            cli: ("download-clients", "bulk-delete", "Delete several download clients by id"),
            mcp: none,
        },
    };
}

impl Family for ImportList {
    const FACES: Faces = Faces {
        list: adapters! {
            cli: ("import-lists", "list", "List configured import lists (secret fields redacted)"),
            mcp: none,
        },
        get: adapters! {
            cli: ("import-lists", "get", "Show one import list by id (secret fields redacted)"),
            mcp: none,
        },
        schema: adapters! {
            cli: (
                "import-lists",
                "schema",
                "List available import-list implementations; filter for one full template"
            ),
            mcp: none,
        },
        create: adapters! {
            cli: (
                "import-lists",
                "create",
                "Create an import list from a JSON file (or `-` for stdin)",
                long: "Create an import list from a JSON file (or `-` for stdin).\n\nBuild the JSON from `sonarr import-lists schema --implementation <X> --output json` and fill in the real secret values: a field still holding `********` is rejected before any request."
            ),
            mcp: none,
        },
        update: adapters! {
            cli: (
                "import-lists",
                "update",
                "Replace an import list from JSON (must include its id); file or `-` for stdin",
                long: "Replace an import list from JSON (must include its id); file or `-` for stdin.\n\nEdit the output of `sonarr import-lists get <ID> --output json` and leave `********` in place to keep the stored secret."
            ),
            mcp: none,
        },
        test: adapters! {
            cli: ("import-lists", "test", "Test an existing import list's configuration by id"),
            mcp: none,
        },
        test_all: adapters! {
            cli: ("import-lists", "test-all", "Test every configured import list"),
            mcp: none,
        },
        delete: adapters! {
            cli: ("import-lists", "delete", "Delete an import list by id"),
            mcp: none,
        },
    };
}

impl BulkFamily for ImportList {
    const BULK_FACES: BulkFaces = BulkFaces {
        bulk_edit: adapters! {
            cli: ("import-lists", "bulk-edit", "Apply the same settings to several import lists"),
            mcp: none,
        },
        bulk_delete: adapters! {
            cli: ("import-lists", "bulk-delete", "Delete several import lists by id"),
            mcp: none,
        },
    };
}

impl Family for Notification {
    const FACES: Faces = Faces {
        list: adapters! {
            cli: ("notifications", "list", "List configured notification connections"),
            mcp: none,
        },
        get: adapters! {
            cli: ("notifications", "get", "Show one notification by id (secret fields redacted)"),
            mcp: none,
        },
        schema: adapters! {
            cli: (
                "notifications",
                "schema",
                "List available notification implementations; filter for one full template"
            ),
            mcp: none,
        },
        create: adapters! {
            cli: (
                "notifications",
                "create",
                "Create a notification from a JSON file (or `-` for stdin)",
                long: "Create a notification from a JSON file (or `-` for stdin).\n\nBuild the JSON from `sonarr notifications schema --implementation <X> --output json` and fill in the real secret values: a field still holding `********` is rejected before any request."
            ),
            mcp: none,
        },
        update: adapters! {
            cli: (
                "notifications",
                "update",
                "Replace a notification from JSON (must include its id); file or `-` for stdin",
                long: "Replace a notification from JSON (must include its id); file or `-` for stdin.\n\nEdit the output of `sonarr notifications get --id <ID> --output json` and leave `********` in place to keep the stored secret."
            ),
            mcp: none,
        },
        test: adapters! {
            cli: ("notifications", "test", "Test an existing notification's configuration by id"),
            mcp: none,
        },
        test_all: adapters! {
            cli: ("notifications", "test-all", "Test every configured notification"),
            mcp: none,
        },
        delete: adapters! {
            cli: ("notifications", "delete", "Delete a notification by id"),
            mcp: none,
        },
    };
}

impl Family for Metadata {
    const FACES: Faces = Faces {
        list: adapters! {
            cli: ("metadata", "list", "List configured metadata providers"),
            mcp: none,
        },
        get: adapters! {
            cli: ("metadata", "get", "Show one metadata provider by id (secret fields redacted)"),
            mcp: none,
        },
        schema: adapters! {
            cli: (
                "metadata",
                "schema",
                "List available metadata provider implementations; filter for one full template"
            ),
            mcp: none,
        },
        create: adapters! {
            cli: (
                "metadata",
                "create",
                "Create a metadata provider from a JSON file (or `-` for stdin)",
                long: "Create a metadata provider from a JSON file (or `-` for stdin).\n\nBuild the JSON from `sonarr metadata schema --implementation <X> --output json` and fill in the real secret values: a field still holding `********` is rejected before any request."
            ),
            mcp: none,
        },
        update: adapters! {
            cli: (
                "metadata",
                "update",
                "Replace a metadata provider from JSON (must include its id); file or `-` for stdin",
                long: "Replace a metadata provider from JSON (must include its id); file or `-` for stdin.\n\nEdit the output of `sonarr metadata get --id <ID> --output json` and leave `********` in place to keep the stored secret."
            ),
            mcp: none,
        },
        test: adapters! {
            cli: ("metadata", "test", "Test an existing metadata provider's configuration by id"),
            mcp: none,
        },
        test_all: adapters! {
            cli: ("metadata", "test-all", "Test every configured metadata provider"),
            mcp: none,
        },
        delete: adapters! {
            cli: ("metadata", "delete", "Delete a metadata provider by id"),
            mcp: none,
        },
    };
}

/// One value for each provider kind, such as the parameters or the output of
/// one operation across every kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kinded<I, D, L, N, M> {
    /// For indexers.
    Indexer(I),
    /// For download clients.
    DownloadClient(D),
    /// For import lists.
    ImportList(L),
    /// For notifications.
    Notification(N),
    /// For metadata consumers.
    Metadata(M),
}

impl<I: Serialize, D: Serialize, L: Serialize, N: Serialize, M: Serialize> Serialize
    for Kinded<I, D, L, N, M>
{
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Indexer(value) => value.serialize(serializer),
            Self::DownloadClient(value) => value.serialize(serializer),
            Self::ImportList(value) => value.serialize(serializer),
            Self::Notification(value) => value.serialize(serializer),
            Self::Metadata(value) => value.serialize(serializer),
        }
    }
}

/// One value for each provider kind with bulk endpoints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BulkKinded<I, D, L> {
    /// For indexers.
    Indexer(I),
    /// For download clients.
    DownloadClient(D),
    /// For import lists.
    ImportList(L),
}

impl<I: Serialize, D: Serialize, L: Serialize> Serialize for BulkKinded<I, D, L> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Indexer(value) => value.serialize(serializer),
            Self::DownloadClient(value) => value.serialize(serializer),
            Self::ImportList(value) => value.serialize(serializer),
        }
    }
}

/// One shared provider operation, chosen per kind by [`AnyKind`].
pub trait PerKind: 'static {
    /// The operation for kind `K`.
    type Op<K: Family>: Operation;
    /// Names and policy of the operation across every kind.
    const SPEC: Spec;
}

/// One bulk provider operation, chosen per kind by [`AnyBulkKind`].
pub trait PerBulkKind: 'static {
    /// The operation for kind `K`.
    type Op<K: BulkFamily>: Operation;
    /// Names and policy of the operation across every bulk kind.
    const SPEC: Spec;
}

type ParamsOf<O> = <O as Operation>::Params;
type OutputOf<O> = <O as Operation>::Output;
type KindOp<T, K> = <T as PerKind>::Op<K>;
type BulkOp<T, K> = <T as PerBulkKind>::Op<K>;

/// The shared operation `T` for whichever kind its parameters name.
pub struct AnyKind<T>(PhantomData<fn() -> T>);

impl<T: PerKind> Operation for AnyKind<T> {
    type Params = Kinded<
        ParamsOf<KindOp<T, Indexer>>,
        ParamsOf<KindOp<T, DownloadClient>>,
        ParamsOf<KindOp<T, ImportList>>,
        ParamsOf<KindOp<T, Notification>>,
        ParamsOf<KindOp<T, Metadata>>,
    >;
    type Output = Kinded<
        OutputOf<KindOp<T, Indexer>>,
        OutputOf<KindOp<T, DownloadClient>>,
        OutputOf<KindOp<T, ImportList>>,
        OutputOf<KindOp<T, Notification>>,
        OutputOf<KindOp<T, Metadata>>,
    >;
    const SPEC: Spec = T::SPEC;

    async fn call(
        client: &SonarrClient,
        params: Self::Params,
    ) -> sonarr_core::Result<Self::Output> {
        Ok(match params {
            Kinded::Indexer(params) => {
                Kinded::Indexer(KindOp::<T, Indexer>::call(client, params).await?)
            }
            Kinded::DownloadClient(params) => {
                Kinded::DownloadClient(KindOp::<T, DownloadClient>::call(client, params).await?)
            }
            Kinded::ImportList(params) => {
                Kinded::ImportList(KindOp::<T, ImportList>::call(client, params).await?)
            }
            Kinded::Notification(params) => {
                Kinded::Notification(KindOp::<T, Notification>::call(client, params).await?)
            }
            Kinded::Metadata(params) => {
                Kinded::Metadata(KindOp::<T, Metadata>::call(client, params).await?)
            }
        })
    }
}

/// The bulk operation `T` for whichever kind its parameters name.
pub struct AnyBulkKind<T>(PhantomData<fn() -> T>);

impl<T: PerBulkKind> Operation for AnyBulkKind<T> {
    type Params = BulkKinded<
        ParamsOf<BulkOp<T, Indexer>>,
        ParamsOf<BulkOp<T, DownloadClient>>,
        ParamsOf<BulkOp<T, ImportList>>,
    >;
    type Output = BulkKinded<
        OutputOf<BulkOp<T, Indexer>>,
        OutputOf<BulkOp<T, DownloadClient>>,
        OutputOf<BulkOp<T, ImportList>>,
    >;
    const SPEC: Spec = T::SPEC;

    async fn call(
        client: &SonarrClient,
        params: Self::Params,
    ) -> sonarr_core::Result<Self::Output> {
        Ok(match params {
            BulkKinded::Indexer(params) => {
                BulkKinded::Indexer(BulkOp::<T, Indexer>::call(client, params).await?)
            }
            BulkKinded::DownloadClient(params) => {
                BulkKinded::DownloadClient(BulkOp::<T, DownloadClient>::call(client, params).await?)
            }
            BulkKinded::ImportList(params) => {
                BulkKinded::ImportList(BulkOp::<T, ImportList>::call(client, params).await?)
            }
        })
    }
}

/// The shared and bulk operations across every provider kind, each served
/// as one MCP tool keyed by `kind`.
pub mod any {
    use super::{BulkFamily, Family, PerBulkKind, PerKind};
    use crate::Spec;

    /// Lists the providers of one kind.
    pub struct List;

    impl PerKind for List {
        type Op<K: Family> = super::List<K>;
        const SPEC: Spec = spec! {
            cli: none,
            mcp: (
                "sonarr_list_providers",
                "List providers",
                "List the configured providers of one kind: indexers, download clients, import lists, notifications or metadata. Secret fields are redacted"
            ),
            policy: READ,
            view: PROVIDERS,
        };
    }

    /// Shows one provider.
    pub struct Get;

    impl PerKind for Get {
        type Op<K: Family> = super::Get<K>;
        const SPEC: Spec = spec! {
            cli: none,
            mcp: (
                "sonarr_get_provider",
                "Get provider",
                "Get one provider of a kind by id. Secret fields are redacted"
            ),
            policy: READ,
            view: PROVIDERS,
        };
    }

    /// Lists the implementation templates of one kind.
    pub struct Schema;

    impl PerKind for Schema {
        type Op<K: Family> = super::Schema<K>;
        const SPEC: Spec = spec! {
            cli: none,
            mcp: (
                "sonarr_get_provider_schema",
                "Get provider schema",
                "List the implementations of a provider kind; pass `implementation` for that one full template, the starting point of a create"
            ),
            policy: READ,
            view: PROVIDER_SCHEMA,
        };
    }

    /// Creates a provider.
    pub struct Create;

    impl PerKind for Create {
        type Op<K: Family> = super::Create<K>;
        const SPEC: Spec = spec! {
            cli: none,
            mcp: (
                "sonarr_create_provider",
                "Create provider",
                "Create a provider of a kind from a full `resource`: a template from sonarr_get_provider_schema with real values filled in. A secret still shown as ******** is refused"
            ),
            policy: EXTERNAL_CREATE,
            view: PROVIDERS,
        };
    }

    /// Replaces a provider.
    pub struct Update;

    impl PerKind for Update {
        type Op<K: Family> = super::Update<K>;
        const SPEC: Spec = spec! {
            cli: none,
            mcp: (
                "sonarr_update_provider",
                "Update provider",
                "Replace a provider of a kind with a full `resource` that includes its id, as sonarr_get_provider returns it, edited. A secret left as ******** keeps the stored value"
            ),
            policy: EXTERNAL_UPDATE,
            view: PROVIDERS,
        };
    }

    /// Tests one provider.
    pub struct Test;

    impl PerKind for Test {
        type Op<K: Family> = super::Test<K>;
        const SPEC: Spec = spec! {
            cli: none,
            mcp: (
                "sonarr_test_provider",
                "Test provider",
                "Test a saved provider's configuration by kind and id"
            ),
            policy: EXTERNAL_ACTION,
            view: PROVIDER_TEST,
        };
    }

    /// Tests every provider of one kind.
    pub struct TestAll;

    impl PerKind for TestAll {
        type Op<K: Family> = super::TestAll<K>;
        const SPEC: Spec = spec! {
            cli: none,
            mcp: (
                "sonarr_test_all_providers",
                "Test all providers",
                "Test every saved provider of one kind"
            ),
            policy: EXTERNAL_ACTION,
            view: PROVIDER_TEST_ALL,
        };
    }

    /// Deletes a provider.
    pub struct Delete;

    impl PerKind for Delete {
        type Op<K: Family> = super::Delete<K>;
        const SPEC: Spec = spec! {
            cli: none,
            mcp: (
                "sonarr_delete_provider",
                "Delete provider",
                "Delete a provider of a kind by id"
            ),
            policy: DELETE,
            view: RECEIPT,
        };
    }

    /// Edits several providers of one kind.
    pub struct BulkEdit;

    impl PerBulkKind for BulkEdit {
        type Op<K: BulkFamily> = super::BulkEdit<K>;
        const SPEC: Spec = spec! {
            cli: none,
            mcp: (
                "sonarr_bulk_edit_providers",
                "Bulk edit providers",
                "Apply the same settings to several indexers, download clients or import lists by id. Each setting applies to the kinds its description names; `tags` goes with `apply_tags`"
            ),
            policy: CLOSED_UPDATE,
            view: PROVIDERS,
        };
    }

    /// Deletes several providers of one kind.
    pub struct BulkDelete;

    impl PerBulkKind for BulkDelete {
        type Op<K: BulkFamily> = super::BulkDelete<K>;
        const SPEC: Spec = spec! {
            cli: none,
            mcp: (
                "sonarr_bulk_delete_providers",
                "Bulk delete providers",
                "Delete several indexers, download clients or import lists by id"
            ),
            policy: DELETE,
            view: RECEIPT,
        };
    }
}
