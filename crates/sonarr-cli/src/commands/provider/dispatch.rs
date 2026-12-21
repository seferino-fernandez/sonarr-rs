//! Provider input, request preparation and dispatch through the catalogue operations.

use std::convert::Infallible;
use std::io::Read;

use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::providers::{self, BulkFamily, Family};
use sonarr_core::SonarrClient;
use sonarr_core::models::{ForceSave, ForceTest};
use sonarr_core::requests::ProviderBulkEdit;

use super::render::{render_get, render_schema, render_summary};
use crate::output::detail::DetailView;
use crate::output::receipt::Receipt;
use crate::output::{Outcome, OutputFormat};
use crate::utils::input::read_json;
use crate::utils::provider::{render_test, render_test_all};

/// CLI presentation and command capabilities of a core provider marker.
pub(crate) trait CliProvider: Family + Sized {
    type Bulk<'a>: RunBulk<'a, Self>;
    const SUMMARY_HEADERS: &'static [&'static str];
    const SCHEMA_HEADERS: &'static [&'static str];
    const SCHEMA_NOUN: &'static str;
    const RECEIPT_NOUN: &'static str;
    const TITLE_FALLBACK: &'static str;
    const EMPTY: &'static str;
    fn summary_row(value: &Self::Resource, mode: OutputFormat) -> Vec<String>;
    fn schema_row(value: &Self::Resource, mode: OutputFormat) -> Vec<String>;
    fn present_fields(value: &Self::Resource) -> Option<&[sonarr_core::models::Field]>;
    fn decorate(value: &Self::Resource, view: &mut DetailView);
}

/// A thin clap command's borrowed input, before configuration is accessed.
pub(crate) trait ProviderCommand {
    type Kind: CliProvider;
    fn input(&self) -> Input<'_, Self::Kind>;
}

pub(crate) enum Input<'a, K: CliProvider> {
    Create {
        source: &'a str,
        force_save: ForceSave,
    },
    Update {
        source: &'a str,
        force_save: ForceSave,
    },
    Other(Operation<'a, K>),
}

/// A command whose JSON input has already been read and parsed.
pub(crate) enum Request<'a, K: CliProvider> {
    Create {
        value: K::Resource,
        force_save: ForceSave,
    },
    Update {
        value: K::Resource,
        force_save: ForceSave,
    },
    Other(Operation<'a, K>),
}

pub(crate) enum Operation<'a, K: CliProvider> {
    List,
    Get(K::Id),
    Schema(Option<&'a str>),
    Test(K::Id),
    TestAll,
    Delete(K::Id),
    Bulk(K::Bulk<'a>),
}

/// Reads JSON, from `stdin` for a `-` source, before configuration or network access.
pub(crate) fn prepare<'a, C: ProviderCommand>(
    command: &'a C,
    stdin: &mut dyn Read,
) -> crate::error::Result<Request<'a, C::Kind>> {
    Ok(match command.input() {
        Input::Create { source, force_save } => Request::Create {
            value: read_json(source, &format!("{} JSON", C::Kind::TITLE_FALLBACK), stdin)?,
            force_save,
        },
        Input::Update { source, force_save } => Request::Update {
            value: read_json(source, &format!("{} JSON", C::Kind::TITLE_FALLBACK), stdin)?,
            force_save,
        },
        Input::Other(operation) => Request::Other(operation),
    })
}

/// Sends a prepared provider command through its catalogue operation.
pub(crate) async fn run<'a, K: CliProvider>(
    request: Request<'a, K>,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'a>> {
    let secrets = client.secrets().clone();
    Ok(match request {
        Request::Create { value, force_save } => {
            let created = providers::Create::<K>::call(client, (value, force_save)).await?;
            Outcome::detail(move |format, out| render_get::<K>(&created, &secrets, format, out))
        }
        Request::Update { value, force_save } => {
            let updated = providers::Update::<K>::call(client, (value, force_save)).await?;
            Outcome::detail(move |format, out| render_get::<K>(&updated, &secrets, format, out))
        }
        Request::Other(operation) => match operation {
            Operation::List => {
                let values = providers::List::<K>::call(client, ()).await?;
                Outcome::list(move |format, out| {
                    render_summary::<K>(&values, &secrets, format, out)
                })
            }
            Operation::Get(id) => {
                let value = providers::Get::<K>::call(client, id).await?;
                Outcome::detail(move |format, out| render_get::<K>(&value, &secrets, format, out))
            }
            Operation::Schema(implementation) => {
                let templates = providers::Schema::<K>::call(client, None).await?;
                Outcome::list(move |format, out| {
                    render_schema::<K>(&templates, implementation, &secrets, format, out)
                })
            }
            Operation::Test(id) => {
                let result = providers::Test::<K>::call(client, (id, ForceTest::No)).await?;
                let failure = (!result.is_valid)
                    .then(|| format!("{} {id} failed its test", K::TITLE_FALLBACK));
                Outcome::detail(move |format, out| render_test(&result, format, out))
                    .checked(failure)
            }
            Operation::TestAll => {
                let results = providers::TestAll::<K>::call(client, ()).await?;
                let failed = results.iter().filter(|result| !result.is_valid).count();
                let failure = (failed > 0).then(|| {
                    format!(
                        "{failed} of {} {} tests failed",
                        results.len(),
                        K::TITLE_FALLBACK
                    )
                });
                Outcome::list(move |format, out| render_test_all(&results, format, out))
                    .checked(failure)
            }
            Operation::Delete(id) => {
                providers::Delete::<K>::call(client, id).await?;
                Outcome::Receipt(Receipt::with_ids("delete", K::RECEIPT_NOUN, &[id]))
            }
            Operation::Bulk(bulk) => bulk.run(client).await?,
        },
    })
}

pub(crate) trait BulkArgs<K: BulkFamily> {
    fn to_request(&self) -> sonarr_core::Result<ProviderBulkEdit<K>>;
}

pub(crate) trait CliBulkProvider: CliProvider + BulkFamily {
    type Args: BulkArgs<Self>;
}

/// Only core markers with bulk support can construct a bulk operation.
pub(crate) enum BulkRequest<'a, K: CliBulkProvider> {
    Edit(&'a K::Args),
    Delete(&'a [K::Id]),
}

pub(crate) trait RunBulk<'a, K: CliProvider> {
    async fn run(self, client: &SonarrClient) -> crate::error::Result<Outcome<'a>>;
}

impl<'a, K: CliBulkProvider> RunBulk<'a, K> for BulkRequest<'a, K> {
    async fn run(self, client: &SonarrClient) -> crate::error::Result<Outcome<'a>> {
        let secrets = client.secrets().clone();
        Ok(match self {
            Self::Edit(args) => {
                let values = providers::BulkEdit::<K>::call(client, args.to_request()?).await?;
                Outcome::list(move |format, out| {
                    render_summary::<K>(&values, &secrets, format, out)
                })
            }
            Self::Delete(ids) => {
                providers::BulkDelete::<K>::call(client, ids.to_vec()).await?;
                Outcome::Receipt(Receipt::with_ids("bulk-delete", K::RECEIPT_NOUN, ids))
            }
        })
    }
}

impl<'a, K: CliProvider> RunBulk<'a, K> for Infallible {
    async fn run(self, _client: &SonarrClient) -> crate::error::Result<Outcome<'a>> {
        match self {}
    }
}
