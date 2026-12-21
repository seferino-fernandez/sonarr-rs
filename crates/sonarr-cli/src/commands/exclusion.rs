//! `sonarr exclusions`: read and manage import-list exclusions.
//!
//! Exclusions block a series (by TVDB id) from being re-added by any import
//! list. `create`/`update` take a complete JSON object (a file path, or `-` for
//! stdin); `update` reads the id from the body. `list` is paged. Sonarr v3 has
//! no bulk-add endpoint, so there is no `bulk-add` here.

use std::io::Read;
use std::slice;

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::import_list_exclusions;
use sonarr_core::SonarrClient;
use sonarr_core::models::ImportListExclusionResource;

use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flat, opt};
use crate::utils::input::read_json;
use crate::utils::paging::{PageArgs, PageMeta};

/// `exclusions` subcommands.
#[derive(Subcommand)]
pub(crate) enum ExclusionCommand {
    /// List import-list exclusions (paged).
    List {
        #[command(flatten)]
        paging: PageArgs,
    },
    /// Show one exclusion by id.
    Get {
        /// Exclusion id.
        id: sonarr_core::models::ImportListExclusionId,
    },
    /// Create an exclusion from a complete JSON object (no id in the body).
    Create {
        /// Path to a JSON exclusion object, or `-` to read stdin.
        source: String,
    },
    /// Replace an exclusion from a complete JSON object (id read from the body).
    Update {
        /// Path to a JSON exclusion object, or `-` to read stdin.
        source: String,
    },
    /// Delete an exclusion by id.
    Delete {
        /// Exclusion id.
        id: sonarr_core::models::ImportListExclusionId,
    },
    /// Delete many exclusions by id.
    BulkDelete {
        /// Exclusion ids to delete.
        #[arg(long, required = true, value_delimiter = ',')]
        ids: Vec<sonarr_core::models::ImportListExclusionId>,
    },
}

/// An `exclusions` subcommand with its JSON input already read and parsed.
pub(crate) enum Request<'a> {
    /// `exclusions create`.
    Create(ImportListExclusionResource),
    /// `exclusions update`.
    Update(ImportListExclusionResource),
    /// A subcommand that reads no JSON input.
    Other(&'a ExclusionCommand),
}

/// Reads and parses an `exclusions` subcommand's JSON input. Runs before
/// configuration is read, so malformed `SOURCE` JSON fails without touching
/// config or Sonarr.
pub(crate) fn prepare<'a>(
    command: &'a ExclusionCommand,
    stdin: &mut dyn Read,
) -> crate::error::Result<Request<'a>> {
    Ok(match command {
        ExclusionCommand::Create { source } => {
            Request::Create(read_json(source, "exclusion JSON", stdin)?)
        }
        ExclusionCommand::Update { source } => {
            Request::Update(read_json(source, "exclusion JSON", stdin)?)
        }
        other @ (ExclusionCommand::List { .. }
        | ExclusionCommand::Get { .. }
        | ExclusionCommand::Delete { .. }
        | ExclusionCommand::BulkDelete { .. }) => Request::Other(other),
    })
}

/// Sends a prepared `exclusions` request.
pub(crate) async fn run<'a>(
    request: Request<'a>,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'a>> {
    match request {
        Request::Create(exclusion) => {
            let created = import_list_exclusions::Create::call(client, exclusion).await?;
            Ok(Outcome::detail(move |format, out| {
                render_one(&created, format, out)
            }))
        }
        Request::Update(exclusion) => {
            let updated = import_list_exclusions::Update::call(client, exclusion).await?;
            Ok(Outcome::detail(move |format, out| {
                render_one(&updated, format, out)
            }))
        }
        Request::Other(command) => run_command(command, client).await,
    }
}

/// Runs an `exclusions` subcommand that reads no JSON input.
async fn run_command<'a>(
    command: &'a ExclusionCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'a>> {
    Ok(match command {
        ExclusionCommand::List {
            paging: page_args @ PageArgs {
                page, page_size, ..
            },
        } => {
            let paging = page_args.to_request();
            let result = import_list_exclusions::List::call(client, paging).await?;
            let total = result.total_records;
            let shown = result.records.as_ref().map_or(0, Vec::len);
            let meta = PageMeta::new(*page, *page_size, total, shown);
            Outcome::paged(meta, move |format, footer, out| {
                render(&result, format, out, footer)
            })
        }
        ExclusionCommand::Get { id } => {
            let exclusion = import_list_exclusions::Get::call(client, *id).await?;
            Outcome::detail(move |format, out| render_one(&exclusion, format, out))
        }
        ExclusionCommand::Delete { id } => {
            import_list_exclusions::Delete::call(client, *id).await?;
            Outcome::Receipt(Receipt::with_ids("delete", "Exclusion", &[*id]))
        }
        ExclusionCommand::BulkDelete { ids } => {
            import_list_exclusions::BulkDelete::call(client, ids.clone()).await?;
            Outcome::Receipt(Receipt::with_ids("bulk-delete", "Exclusion", ids))
        }
        // Read in [`prepare`] and sent by [`run`].
        ExclusionCommand::Create { .. } | ExclusionCommand::Update { .. } => {
            return Err(crate::error::CliError::not_sent_here());
        }
    })
}

fn render(
    paging: &sonarr_core::models::ImportListExclusionResourcePagingResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
    page: Option<PageMeta>,
) -> crate::error::Result<()> {
    let exclusions = paging.records.as_ref().map_or(&[][..], Vec::as_slice);
    output::emit(
        &output::Paged::new(
            &ExclusionView { exclusions },
            paging.page,
            paging.page_size,
            paging.total_records,
        ),
        output,
        page,
        out,
    )
}

fn render_one(
    exclusion: &ImportListExclusionResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(
        &output::Object {
            value: exclusion,
            view: ExclusionView {
                exclusions: slice::from_ref(exclusion),
            },
        },
        output,
        None,
        out,
    )
}

fn rows(exclusions: &[ImportListExclusionResource]) -> Vec<Vec<String>> {
    exclusions
        .iter()
        .map(|e| {
            vec![
                opt(e.id.as_ref()),
                opt(e.tvdb_id.as_ref()),
                flat(e.title.as_ref()),
            ]
        })
        .collect()
}

struct ExclusionView<'a> {
    exclusions: &'a [ImportListExclusionResource],
}
impl output::Render for ExclusionView<'_> {
    type Data = [ImportListExclusionResource];
    fn data(&self) -> &Self::Data {
        self.exclusions
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["ID", "TVDB ID", "Title"];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        let exclusions = self.exclusions;

        rows(exclusions)
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No exclusions.")
    }
}

#[cfg(test)]
mod tests {
    use super::rows;
    use sonarr_core::models::ImportListExclusionResource;

    #[test]
    fn rows_show_id_tvdb_id_and_title() {
        let exclusion = ImportListExclusionResource {
            id: Some(crate::utils::test_ids::id(11)),
            tvdb_id: Some(81189),
            title: Some("Breaking Bad".to_string()),
            ..ImportListExclusionResource::default()
        };
        assert_eq!(rows(&[exclusion])[0], ["11", "81189", "Breaking Bad"]);
    }
}
