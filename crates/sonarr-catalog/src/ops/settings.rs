//! Config singletons: naming, media management, indexer, download client and
//! import list settings.

use std::marker::PhantomData;

use serde::{Serialize, Serializer};
use sonarr_core::SonarrClient;
use sonarr_core::client::settings::{
    ConfigSection, DownloadClient, ImportList, Indexer, MediaManagement, Naming,
    NamingExamplesQuery,
};
use sonarr_core::models::NamingExampleResource;

use crate::{Adapters, Operation, Policy, Spec, View, views};

/// A config section the catalogue exposes.
pub trait Section: ConfigSection + 'static {
    /// The faces of the read.
    const GET: Adapters;
    /// The faces of the update.
    const UPDATE: Adapters;
    /// The fields the section's view shows.
    const VIEW: View;
}

/// Shows config section `S`.
pub struct Get<S>(PhantomData<fn() -> S>);

impl<S: Section> Operation for Get<S> {
    type Params = ();
    type Output = S::Resource;
    const SPEC: Spec = Spec {
        adapters: S::GET,
        policy: Policy::READ,
        view: S::VIEW,
        queued: false,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<S::Resource> {
        client.settings::<S>().get().await
    }
}

/// Replaces config section `S`.
pub struct Update<S>(PhantomData<fn() -> S>);

impl<S: Section> Operation for Update<S> {
    type Params = S::Resource;
    type Output = S::Resource;
    const SPEC: Spec = Spec {
        adapters: S::UPDATE,
        policy: Policy::CLOSED_UPDATE,
        view: S::VIEW,
        queued: false,
    };

    async fn call(client: &SonarrClient, config: S::Resource) -> sonarr_core::Result<S::Resource> {
        client.settings::<S>().update(config).await
    }
}

/// Renders example file names for the saved naming config or a candidate.
pub struct NamingExamples;

impl Operation for NamingExamples {
    type Params = NamingExamplesQuery;
    type Output = NamingExampleResource;
    const SPEC: Spec = spec! {
        cli: (
            "settings",
            "naming-examples",
            "Preview rendered example filenames for the saved naming config, or for a candidate given by the flags below",
            long: "Preview rendered example filenames for the saved naming config, or for a candidate given by the flags below.\n\nSonarr ignores every format flag unless `--id` is non-zero (it renders the saved config instead), and any field left out takes an empty default. So start from `settings get naming` and pass the whole candidate, including its `--id`."
        ),
        mcp: (
            "sonarr_get_naming_examples",
            "Get naming examples",
            "Preview rendered example filenames for the saved naming config, or for a candidate passed as naming fields. Sonarr ignores every format field unless `id` is non-zero (it renders the saved config instead), and omitted fields take empty defaults: start from sonarr_get_settings with section naming and send the whole candidate with its id"
        ),
        policy: READ,
        view: NAMING_EXAMPLES,
    };

    async fn call(
        client: &SonarrClient,
        query: NamingExamplesQuery,
    ) -> sonarr_core::Result<NamingExampleResource> {
        client.settings::<Naming>().examples(query).await
    }
}

impl Section for Naming {
    const GET: Adapters = adapters! {
        cli: ("settings", "get naming", "Print the current naming settings"),
        mcp: none,
    };
    const UPDATE: Adapters = adapters! {
        cli: ("settings", "update naming", "Replace the naming settings from a JSON file (or `-` for stdin)"),
        mcp: none,
    };
    const VIEW: View = views::NAMING;
}

impl Section for MediaManagement {
    const GET: Adapters = adapters! {
        cli: ("settings", "get media-management", "Print the current media-management settings"),
        mcp: none,
    };
    const UPDATE: Adapters = adapters! {
        cli: (
            "settings",
            "update media-management",
            "Replace the media-management settings from a JSON file (or `-` for stdin)"
        ),
        mcp: none,
    };
    const VIEW: View = views::MEDIA_MANAGEMENT;
}

impl Section for Indexer {
    const GET: Adapters = adapters! {
        cli: ("settings", "get indexer", "Print the current indexer settings"),
        mcp: none,
    };
    const UPDATE: Adapters = adapters! {
        cli: ("settings", "update indexer", "Replace the indexer settings from a JSON file (or `-` for stdin)"),
        mcp: none,
    };
    const VIEW: View = views::INDEXER_SETTINGS;
}

impl Section for DownloadClient {
    const GET: Adapters = adapters! {
        cli: ("settings", "get download-client", "Print the current download-client settings"),
        mcp: none,
    };
    const UPDATE: Adapters = adapters! {
        cli: (
            "settings",
            "update download-client",
            "Replace the download-client settings from a JSON file (or `-` for stdin)"
        ),
        mcp: none,
    };
    const VIEW: View = views::DOWNLOAD_CLIENT_SETTINGS;
}

impl Section for ImportList {
    const GET: Adapters = adapters! {
        cli: ("settings", "get import-list", "Print the current import-list settings"),
        mcp: none,
    };
    const UPDATE: Adapters = adapters! {
        cli: ("settings", "update import-list", "Replace the import-list settings from a JSON file (or `-` for stdin)"),
        mcp: none,
    };
    const VIEW: View = views::IMPORT_LIST_SETTINGS;
}

/// One value for each config section, such as the parameters or the output
/// of one operation across every section.
#[derive(Clone, Debug, PartialEq)]
pub enum Sectioned<N, M, I, D, L> {
    /// For the naming section.
    Naming(N),
    /// For the media-management section.
    MediaManagement(M),
    /// For the indexer section.
    Indexer(I),
    /// For the download-client section.
    DownloadClient(D),
    /// For the import-list section.
    ImportList(L),
}

impl<N: Serialize, M: Serialize, I: Serialize, D: Serialize, L: Serialize> Serialize
    for Sectioned<N, M, I, D, L>
{
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Naming(value) => value.serialize(serializer),
            Self::MediaManagement(value) => value.serialize(serializer),
            Self::Indexer(value) => value.serialize(serializer),
            Self::DownloadClient(value) => value.serialize(serializer),
            Self::ImportList(value) => value.serialize(serializer),
        }
    }
}

/// One settings operation, chosen per section by [`AnySection`].
pub trait PerSection: 'static {
    /// The operation for section `S`.
    type Op<S: Section>: Operation;
    /// Names and policy of the operation across every section.
    const SPEC: Spec;
}

type ParamsOf<O> = <O as Operation>::Params;
type OutputOf<O> = <O as Operation>::Output;
type SectionOp<T, S> = <T as PerSection>::Op<S>;

/// The settings operation `T` for whichever section its parameters name.
pub struct AnySection<T>(PhantomData<fn() -> T>);

impl<T: PerSection> Operation for AnySection<T> {
    type Params = Sectioned<
        ParamsOf<SectionOp<T, Naming>>,
        ParamsOf<SectionOp<T, MediaManagement>>,
        ParamsOf<SectionOp<T, Indexer>>,
        ParamsOf<SectionOp<T, DownloadClient>>,
        ParamsOf<SectionOp<T, ImportList>>,
    >;
    type Output = Sectioned<
        OutputOf<SectionOp<T, Naming>>,
        OutputOf<SectionOp<T, MediaManagement>>,
        OutputOf<SectionOp<T, Indexer>>,
        OutputOf<SectionOp<T, DownloadClient>>,
        OutputOf<SectionOp<T, ImportList>>,
    >;
    const SPEC: Spec = T::SPEC;

    async fn call(
        client: &SonarrClient,
        params: Self::Params,
    ) -> sonarr_core::Result<Self::Output> {
        Ok(match params {
            Sectioned::Naming(params) => {
                Sectioned::Naming(SectionOp::<T, Naming>::call(client, params).await?)
            }
            Sectioned::MediaManagement(params) => Sectioned::MediaManagement(
                SectionOp::<T, MediaManagement>::call(client, params).await?,
            ),
            Sectioned::Indexer(params) => {
                Sectioned::Indexer(SectionOp::<T, Indexer>::call(client, params).await?)
            }
            Sectioned::DownloadClient(params) => Sectioned::DownloadClient(
                SectionOp::<T, DownloadClient>::call(client, params).await?,
            ),
            Sectioned::ImportList(params) => {
                Sectioned::ImportList(SectionOp::<T, ImportList>::call(client, params).await?)
            }
        })
    }
}

/// The settings operations across every section, each served as one MCP
/// tool keyed by `section`.
pub mod any {
    use super::{PerSection, Section};
    use crate::Spec;

    /// Shows one config section.
    pub struct Get;

    impl PerSection for Get {
        type Op<S: Section> = super::Get<S>;
        const SPEC: Spec = spec! {
            cli: none,
            mcp: (
                "sonarr_get_settings",
                "Get settings",
                "Get one settings section: naming (file and folder formats), media_management, indexer (RSS interval, retention), download_client or import_list (list sync level)"
            ),
            policy: READ,
            view: SETTINGS,
        };
    }

    /// Replaces one config section.
    pub struct Update;

    impl PerSection for Update {
        type Op<S: Section> = super::Update<S>;
        const SPEC: Spec = spec! {
            cli: none,
            mcp: (
                "sonarr_update_settings",
                "Update settings",
                "Replace one settings section with a full `settings` object, as sonarr_get_settings returns it for that section, edited"
            ),
            policy: CLOSED_UPDATE,
            view: SETTINGS,
        };
    }
}
