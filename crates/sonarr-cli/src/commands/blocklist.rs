//! `sonarr blocklist`: view and clear the blocklist.

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::{Page, blocklist};
use sonarr_core::SonarrClient;
use sonarr_core::client::BlocklistQuery;
use sonarr_core::models::{BlocklistResource, DownloadProtocol};

use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flat, format, opt};
use crate::utils::paging::{PageArgs, PageMeta};

/// `blocklist` subcommands.
#[derive(Subcommand)]
pub(crate) enum BlocklistCommand {
    /// List blocklist entries (paged).
    List {
        #[command(flatten)]
        paging: PageArgs,
        /// Filter to a series id (repeatable).
        #[arg(long,
            action = clap::ArgAction::Append)]
        series_id: Vec<sonarr_core::models::SeriesId>,
        /// Filter to a download protocol (repeatable).
        #[arg(long, value_enum, action = clap::ArgAction::Append)]
        protocol: Vec<DownloadProtocol>,
    },
    /// Remove a single blocklist entry.
    Delete {
        /// Blocklist entry id.
        id: sonarr_core::models::BlocklistId,
    },
    /// Remove every blocklist entry.
    Clear,
}

/// Runs a `blocklist` subcommand.
pub(crate) async fn run(
    command: &BlocklistCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match command {
        BlocklistCommand::List {
            paging: page_args @ PageArgs {
                page, page_size, ..
            },
            series_id,
            protocol,
        } => {
            let query = BlocklistQuery {
                series_ids: series_id.clone(),
                protocols: protocol.clone(),
            };
            let result = blocklist::List::call(
                client,
                Page {
                    paging: page_args.to_request(),
                    query,
                },
            )
            .await?;
            let records = result.records.as_ref().map_or(0, Vec::len);
            let meta = PageMeta::new(*page, *page_size, result.total_records, records);
            Outcome::paged(meta, move |format, footer, out| {
                render(&result, format, out, footer)
            })
        }
        BlocklistCommand::Delete { id } => {
            blocklist::Remove::call(client, *id).await?;
            Outcome::Receipt(Receipt::with_ids("delete", "Blocklist", &[*id]))
        }
        BlocklistCommand::Clear => {
            let cleared = blocklist::Clear::call(client, ()).await?;
            Outcome::Receipt(Receipt::count("clear", cleared))
        }
    })
}

fn render(
    paging: &sonarr_core::models::BlocklistResourcePagingResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
    page: Option<PageMeta>,
) -> crate::error::Result<()> {
    let items = paging.records.as_ref().map_or(&[][..], Vec::as_slice);
    output::emit(
        &output::Paged::new(
            &BlocklistView { items },
            paging.page,
            paging.page_size,
            paging.total_records,
        ),
        output,
        page,
        out,
    )
}

struct BlocklistView<'a> {
    items: &'a [BlocklistResource],
}
impl output::Render for BlocklistView<'_> {
    type Data = [BlocklistResource];
    fn data(&self) -> &Self::Data {
        self.items
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = [
            "ID",
            "Series ID",
            "Source Title",
            "Date",
            "Protocol",
            "Indexer",
        ];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let items = self.items;
        items
            .iter()
            .map(|b| {
                let date = if mode.is_table() {
                    format::datetime_opt(b.date.as_ref())
                } else {
                    format::rfc3339_opt(b.date.as_ref())
                };
                vec![
                    opt(b.id.as_ref()),
                    opt(b.series_id.as_ref()),
                    flat(b.source_title.as_ref()),
                    date,
                    b.protocol
                        .as_ref()
                        .map_or_default(|p| format::humanize_enum(&p.to_string())),
                    flat(b.indexer.as_ref()),
                ]
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("Blocklist is empty.")
    }
}

#[cfg(test)]
mod tests {
    use sonarr_core::models::BlocklistResource;

    fn rows(items: &[BlocklistResource], mode: crate::output::OutputFormat) -> Vec<Vec<String>> {
        crate::output::Render::rows(&super::BlocklistView { items }, mode)
    }

    fn item() -> BlocklistResource {
        BlocklistResource {
            id: Some(crate::utils::test_ids::id(1)),
            date: Some("2026-01-14T04:29:53Z".parse::<jiff::Timestamp>().unwrap()),
            ..Default::default()
        }
    }

    #[test]
    fn raw_date_for_csv() {
        assert_eq!(
            rows(&[item()], crate::output::OutputFormat::Csv)[0][3],
            "2026-01-14T04:29:53Z"
        );
    }

    #[test]
    fn humanized_date_for_table() {
        assert_eq!(
            rows(&[item()], crate::output::OutputFormat::Table)[0][3].len(),
            16
        );
    }
}
