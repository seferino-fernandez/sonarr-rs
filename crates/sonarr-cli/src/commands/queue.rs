//! `sonarr queue`: inspect and act on the download queue.

use std::slice;

use clap::{Args, Subcommand};
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::{Page, queue};
use sonarr_core::SonarrClient;
use sonarr_core::client::QueueQuery;
use sonarr_core::models::{DownloadProtocol, QueueResource, QueueStatus, QueueStatusResource};

use crate::output::detail::{DetailView, push_field};
use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flat, format, opt};
use crate::utils::filters::switch;
use crate::utils::paging::{PageArgs, PageMeta};

/// `queue` subcommands.
#[derive(Subcommand)]
pub(crate) enum QueueCommand {
    /// List queued downloads (paged).
    List(QueueListArgs),
    /// Show aggregate queue counts and error/warning flags.
    Status,
    /// Show a single queue item as a detail card.
    Get {
        /// Queue item id.
        id: sonarr_core::models::QueueItemId,
    },
    /// Force-grab a pending/delayed queue item.
    Grab {
        /// Queue item id.
        id: sonarr_core::models::QueueItemId,
    },
    /// Force-grab several pending/delayed queue items.
    BulkGrab {
        /// Queue item ids.
        #[arg(required = true)]
        ids: Vec<sonarr_core::models::QueueItemId>,
    },
    /// Remove a queue item.
    Delete {
        /// Queue item id.
        id: sonarr_core::models::QueueItemId,
        /// Also delete the download from the download client.
        #[arg(long)]
        remove_from_client: Option<sonarr_core::models::RemoveFromClient>,
        /// Add the release to the blocklist.
        #[arg(long, action = clap::ArgAction::SetTrue)]
        blocklist: sonarr_core::models::Blocklist,
        /// Do not search for a replacement after removal.
        #[arg(long, action = clap::ArgAction::SetTrue)]
        skip_redownload: sonarr_core::models::SkipRedownload,
        /// Sonarr acts on `--change-category true` only with `--remove-from-client false`,
        /// marking the download imported in the client.
        #[arg(long)]
        change_category: Option<bool>,
    },
    /// Remove several queue items at once.
    BulkDelete {
        /// Queue item ids.
        #[arg(long, required = true, value_delimiter = ',')]
        ids: Vec<sonarr_core::models::QueueItemId>,
        /// Also delete the downloads from the download client.
        #[arg(long)]
        remove_from_client: Option<sonarr_core::models::RemoveFromClient>,
        /// Add the releases to the blocklist.
        #[arg(long, action = clap::ArgAction::SetTrue)]
        blocklist: sonarr_core::models::Blocklist,
        /// Do not search for replacements after removal.
        #[arg(long, action = clap::ArgAction::SetTrue)]
        skip_redownload: sonarr_core::models::SkipRedownload,
        /// Sonarr acts on `--change-category true` only with `--remove-from-client false`,
        /// marking the download imported in the client.
        #[arg(long)]
        change_category: Option<bool>,
    },
}

/// Arguments of `queue list`.
#[derive(Args)]
pub(crate) struct QueueListArgs {
    #[command(flatten)]
    paging: PageArgs,
    /// Filter to a series id (repeatable).
    #[arg(long,
        action = clap::ArgAction::Append)]
    series_id: Vec<sonarr_core::models::SeriesId>,
    /// Filter to a queue status (repeatable).
    #[arg(long, value_enum, action = clap::ArgAction::Append)]
    status: Vec<QueueStatus>,
    /// Filter to one download protocol.
    #[arg(long, value_enum)]
    protocol: Option<DownloadProtocol>,
    /// Filter to a language id (repeatable).
    #[arg(long, action = clap::ArgAction::Append)]
    language: Vec<i32>,
    /// Filter to a quality id (repeatable).
    #[arg(long, action = clap::ArgAction::Append)]
    quality: Vec<i32>,
    /// Include items Sonarr cannot match to a series.
    #[arg(long)]
    include_unknown_series_items: bool,
    /// Embed each item's series (`false` to leave it out).
    #[arg(long, action = clap::ArgAction::Set, default_value_t = true)]
    include_series: bool,
    /// Embed each item's episode (`false` to leave it out).
    #[arg(long, action = clap::ArgAction::Set, default_value_t = true)]
    include_episode: bool,
}

impl QueueListArgs {
    fn query(&self) -> QueueQuery {
        QueueQuery {
            series_ids: self.series_id.clone(),
            include_unknown_series_items: switch(self.include_unknown_series_items),
            include_series: Some(self.include_series),
            include_episode: Some(self.include_episode),
            protocol: self.protocol.clone(),
            languages: self.language.clone(),
            quality: self.quality.clone(),
            status: self.status.clone(),
        }
    }
}

/// Lists one page of queued downloads.
async fn run_list(
    args: &QueueListArgs,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    let result = queue::List::call(
        client,
        Page {
            paging: args.paging.to_request(),
            query: args.query(),
        },
    )
    .await?;
    let records = result.records.as_ref().map_or(0, Vec::len);
    let meta = PageMeta::new(
        args.paging.page,
        args.paging.page_size,
        result.total_records,
        records,
    );
    Ok(Outcome::paged(meta, move |format, page, out| {
        render(&result, format, out, page)
    }))
}

/// What `queue delete` and `queue bulk-delete` ask Sonarr to do with the downloads.
fn removal(
    remove_from_client: Option<sonarr_core::models::RemoveFromClient>,
    blocklist: sonarr_core::models::Blocklist,
    skip_redownload: sonarr_core::models::SkipRedownload,
    change_category: Option<bool>,
) -> queue::Removal {
    queue::Removal {
        remove_from_client,
        blocklist,
        skip_redownload,
        change_category,
    }
}

/// Runs a `queue` subcommand.
pub(crate) async fn run(
    command: &QueueCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match command {
        QueueCommand::List(args) => return run_list(args, client).await,
        QueueCommand::Status => {
            let status = queue::Status::call(client, ()).await?;
            Outcome::detail(move |format, out| render_status(&status, format, out))
        }
        QueueCommand::Get { id } => {
            let item = queue::Get::call(client, *id).await?;
            Outcome::detail(move |format, out| render_get(&item, format, out))
        }
        QueueCommand::Grab { id } => {
            queue::Grab::call(client, *id).await?;
            Outcome::Receipt(Receipt::with_ids("grab", "Queue Item", &[*id]))
        }
        QueueCommand::BulkGrab { ids } => {
            queue::BulkGrab::call(client, ids.clone()).await?;
            Outcome::Receipt(Receipt::with_ids("bulk-grab", "Queue Item", ids))
        }
        QueueCommand::Delete {
            id,
            remove_from_client,
            blocklist,
            skip_redownload,
            change_category,
        } => {
            queue::Remove::call(
                client,
                (
                    *id,
                    removal(
                        *remove_from_client,
                        *blocklist,
                        *skip_redownload,
                        *change_category,
                    ),
                ),
            )
            .await?;
            Outcome::Receipt(Receipt::with_ids("delete", "Queue Item", &[*id]))
        }
        QueueCommand::BulkDelete {
            ids,
            remove_from_client,
            blocklist,
            skip_redownload,
            change_category,
        } => {
            queue::BulkRemove::call(
                client,
                (
                    ids.clone(),
                    removal(
                        *remove_from_client,
                        *blocklist,
                        *skip_redownload,
                        *change_category,
                    ),
                ),
            )
            .await?;
            Outcome::Receipt(Receipt::with_ids("bulk-delete", "Queue Item", ids))
        }
    })
}

/// `queue list` csv/json columns — the byte-for-byte scripting contract. Never
/// gains the table-only `Progress` column.
const CSV_HEADERS: [&str; 8] = [
    "ID",
    "Title",
    "Status",
    "Series ID",
    "Size",
    "Sizeleft",
    "Timeleft",
    "Indexer",
];

/// `queue list` table columns — `CSV_HEADERS` plus a `Progress` column inserted
/// after `Sizeleft` (table mode only; see [`QueueView`]).
const TABLE_HEADERS: [&str; 9] = [
    "ID",
    "Title",
    "Status",
    "Series ID",
    "Size",
    "Sizeleft",
    "Progress",
    "Timeleft",
    "Indexer",
];

fn render(
    paging: &sonarr_core::models::QueueResourcePagingResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
    page: Option<PageMeta>,
) -> crate::error::Result<()> {
    let items = paging.records.as_ref().map_or(&[][..], Vec::as_slice);
    output::emit(
        &output::Paged::new(
            &QueueView { items },
            paging.page,
            paging.page_size,
            paging.total_records,
        ),
        output,
        page,
        out,
    )
}

/// Renders a queue item as a JSON object, an eight-column CSV row or a table detail card.
fn render_get(
    item: &QueueResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(
        &output::Detail {
            list: output::Object {
                value: item,
                view: QueueView {
                    items: slice::from_ref(item),
                },
            },
            card: |color| render_queue_detail(item, color),
        },
        output,
        None,
        out,
    )
}

/// Renders the download progress as `bar  percent` (table only). Empty when the
/// size is unknown or non-positive (guards the divide; no `NaN`).
fn progress_line(size: Option<f64>, sizeleft: Option<f64>) -> String {
    match (size, sizeleft) {
        (Some(size), Some(left)) if size > 0.0 => {
            let frac = 1.0 - left / size;
            format!(
                "{}  {}",
                format::bar(frac, 10),
                format::percent(frac * 100.0)
            )
        }
        _ => String::new(),
    }
}

/// Builds the `Series - S02E05 - Title` line from the nested series/episode.
/// Empty parts are dropped; an all-empty result yields `""` (skipped by
/// `push_field`).
fn episode_line(q: &QueueResource) -> String {
    let series = q.series.as_ref().map_or_default(|s| flat(s.title.as_ref()));
    let se = q.episode.as_ref().map_or_default(|e| {
        format!(
            "S{:02}E{:02}",
            e.season_number.unwrap_or(0),
            e.episode_number.unwrap_or(0),
        )
    });
    let ep_title = q
        .episode
        .as_ref()
        .map_or_default(|e| flat(e.title.as_ref()));
    [series, se, ep_title]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" - ")
}

/// Builds the table detail card for a queue item shown as a JSON object or CSV row in other modes.
fn render_queue_detail(q: &QueueResource, color: bool) -> String {
    let title = {
        let t = flat(q.title.as_ref());
        if t.is_empty() {
            match q.id {
                Some(id) => format!("queue item {id}"),
                None => "queue item".to_string(),
            }
        } else {
            t
        }
    };
    let mut view = DetailView::new(title);

    if let Some(id) = q.id {
        view.badge(format!("id {id}"));
    }
    if let Some(status) = q.status.as_ref() {
        view.badge(format::humanize_enum(&status.to_string()));
    }
    if let Some(protocol) = q.protocol.as_ref() {
        view.badge(format::humanize_enum(&protocol.to_string()));
    }

    let quality = q
        .quality
        .as_ref()
        .and_then(|qm| qm.quality.as_ref())
        .map_or_default(|ql| flat(ql.name.as_ref()));

    let mut fields: Vec<(String, String)> = Vec::new();
    push_field(&mut fields, "Progress", progress_line(q.size, q.sizeleft));
    push_field(&mut fields, "Size", format::bytes_opt_f64(q.size.as_ref()));
    push_field(&mut fields, "Time Left", flat(q.timeleft.as_ref()));
    push_field(
        &mut fields,
        "ETA",
        format::datetime_opt(q.estimated_completion_time.as_ref()),
    );
    push_field(&mut fields, "Added", format::datetime_opt(q.added.as_ref()));
    push_field(&mut fields, "Episode", episode_line(q));
    push_field(&mut fields, "Quality", quality);
    push_field(&mut fields, "Indexer", flat(q.indexer.as_ref()));
    push_field(&mut fields, "Download", flat(q.download_client.as_ref()));
    push_field(&mut fields, "Output Path", flat(q.output_path.as_ref()));
    push_field(&mut fields, "Error", flat(q.error_message.as_ref()));
    if !fields.is_empty() {
        view.fields(None, fields);
    }

    if let Some(list) = q.status_messages.as_ref()
        && !list.is_empty()
    {
        let msg_rows = list
            .iter()
            .map(|m| {
                let detail = m.messages.as_ref().map_or_default(|v| v.join("; "));
                vec![flat(m.title.as_ref()), detail]
            })
            .collect::<Vec<_>>();
        view.table(Some("Messages"), &["Title", "Detail"], msg_rows, None);
    }

    view.render(color)
}

fn render_status(
    status: &QueueStatusResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&RenderStatusView { status }, output, None, out)
}

struct QueueView<'a> {
    items: &'a [QueueResource],
}
impl output::Render for QueueView<'_> {
    type Data = [QueueResource];
    fn data(&self) -> &Self::Data {
        self.items
    }
    fn headers(&self, mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers: &[&str] = if mode.is_table() {
            &TABLE_HEADERS
        } else {
            &CSV_HEADERS
        };
        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let items = self.items;
        items
            .iter()
            .map(|q| {
                let (size, sizeleft) = if mode.is_table() {
                    (
                        format::bytes_opt_f64(q.size.as_ref()),
                        format::bytes_opt_f64(q.sizeleft.as_ref()),
                    )
                } else {
                    (opt(q.size.as_ref()), opt(q.sizeleft.as_ref()))
                };
                let mut row = vec![
                    opt(q.id.as_ref()),
                    flat(q.title.as_ref()),
                    q.status
                        .as_ref()
                        .map_or_default(|s| format::humanize_enum(&s.to_string())),
                    opt(q.series_id.as_ref()),
                    size,
                    sizeleft,
                ];
                if mode.is_table() {
                    row.push(progress_line(q.size, q.sizeleft));
                }
                row.push(flat(q.timeleft.as_ref()));
                row.push(flat(q.indexer.as_ref()));
                row
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("Queue is empty.")
    }
}

struct RenderStatusView<'a> {
    status: &'a QueueStatusResource,
}
impl output::Render for RenderStatusView<'_> {
    type Data = QueueStatusResource;
    fn data(&self) -> &Self::Data {
        self.status
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["Total", "Count", "Unknown", "Errors", "Warnings"];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        let status = self.status;

        let rows = vec![vec![
            opt(status.total_count.as_ref()),
            opt(status.count.as_ref()),
            opt(status.unknown_count.as_ref()),
            opt(status.errors.as_ref()),
            opt(status.warnings.as_ref()),
        ]];
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::QueueCommand;
    use super::{CSV_HEADERS, TABLE_HEADERS, progress_line, render_queue_detail};
    use sonarr_core::models::{
        DownloadProtocol, EpisodeResource, Quality, QualityModel, QueueResource, QueueStatus,
        SeriesResource, TrackedDownloadStatusMessage,
    };

    fn rows(items: &[QueueResource], mode: crate::output::OutputFormat) -> Vec<Vec<String>> {
        crate::output::Render::rows(&super::QueueView { items }, mode)
    }

    #[test]
    fn queue_list_repeats_series_id_and_parses_status() {
        let cli = crate::cli::Cli::try_parse_from([
            "sonarr",
            "queue",
            "list",
            "--series-id",
            "1",
            "--series-id",
            "2",
            "--status",
            "downloading",
        ])
        .expect("parse queue list");
        let crate::cli::Command::Queue {
            command:
                QueueCommand::List(super::QueueListArgs {
                    series_id,
                    status,
                    protocol,
                    include_unknown_series_items,
                    include_series,
                    include_episode,
                    ..
                }),
        } = cli.command
        else {
            panic!("expected `queue list`");
        };
        assert_eq!(series_id, crate::utils::test_ids::ids([1, 2]));
        assert_eq!(status, [QueueStatus::Downloading]);
        assert_eq!(protocol, None);
        assert!(!include_unknown_series_items);
        assert!(include_series, "--include-series defaults to true");
        assert!(include_episode, "--include-episode defaults to true");
    }

    #[test]
    fn queue_list_parses_protocol_and_include_false() {
        let cli = crate::cli::Cli::try_parse_from([
            "sonarr",
            "queue",
            "list",
            "--protocol",
            "torrent",
            "--include-series",
            "false",
            "--include-episode",
            "false",
        ])
        .expect("parse queue list");
        let crate::cli::Command::Queue {
            command:
                QueueCommand::List(super::QueueListArgs {
                    protocol,
                    include_series,
                    include_episode,
                    ..
                }),
        } = cli.command
        else {
            panic!("expected `queue list`");
        };
        assert_eq!(protocol, Some(DownloadProtocol::Torrent));
        assert!(!include_series);
        assert!(!include_episode);
    }

    #[test]
    fn queue_remove_parses_change_category_with_remove_from_client_false() {
        let cli = crate::cli::Cli::try_parse_from([
            "sonarr",
            "queue",
            "delete",
            "5",
            "--remove-from-client",
            "false",
            "--change-category",
            "true",
        ])
        .expect("parse queue delete");
        let crate::cli::Command::Queue {
            command:
                QueueCommand::Delete {
                    id,
                    remove_from_client,
                    change_category,
                    ..
                },
        } = cli.command
        else {
            panic!("expected `queue delete`");
        };
        assert_eq!(id, crate::utils::test_ids::id(5));
        assert_eq!(
            remove_from_client,
            Some(sonarr_core::models::RemoveFromClient::No)
        );
        assert_eq!(change_category, Some(true));
    }

    fn item() -> QueueResource {
        QueueResource {
            size: Some(3_173_745_950.0),
            sizeleft: Some(0.0),
            ..Default::default()
        }
    }

    fn rich_item() -> QueueResource {
        QueueResource {
            id: Some(crate::utils::test_ids::id(42)),
            title: Some("The Mandalorian S02E05".to_string()),
            status: Some(QueueStatus::Downloading),
            protocol: Some(DownloadProtocol::Torrent),
            size: Some(1000.0),
            sizeleft: Some(280.0),
            timeleft: Some("00:12:34".to_string()),
            indexer: Some("SomeIndexer".to_string()),
            download_client: Some("qBittorrent".to_string()),
            error_message: Some("stalled".to_string()),
            series: Some(SeriesResource {
                title: Some("The Mandalorian".to_string()),
                ..Default::default()
            }),
            episode: Some(EpisodeResource {
                season_number: Some(2),
                episode_number: Some(5),
                title: Some("Chapter 13".to_string()),
                ..Default::default()
            }),
            quality: Some(QualityModel {
                quality: Some(Quality {
                    name: Some("WEBDL-1080p".to_string()),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            status_messages: Some(vec![TrackedDownloadStatusMessage {
                title: Some("Not an upgrade".to_string()),
                messages: Some(vec!["Existing file is better".to_string()]),
                extra: sonarr_core::models::UnknownFields::default(),
            }]),
            ..Default::default()
        }
    }

    #[test]
    fn raw_bytes_for_csv() {
        assert_eq!(
            rows(&[item()], crate::output::OutputFormat::Csv)[0][4],
            "3173745950"
        );
    }

    #[test]
    fn humanized_bytes_for_table() {
        assert!(rows(&[item()], crate::output::OutputFormat::Table)[0][4].ends_with("GiB"));
    }

    #[test]
    fn card_has_title_badges_progress_episode_quality_error() {
        let card = render_queue_detail(&rich_item(), false);
        assert!(card.contains("The Mandalorian S02E05"));
        assert!(card.contains("id 42"));
        assert!(card.contains("Downloading"));
        assert!(card.contains("Torrent"));
        // 280/1000 left => 72% done, with a bar.
        assert!(card.contains("72%"));
        assert!(card.contains('█'));
        assert!(card.contains("The Mandalorian - S02E05 - Chapter 13"));
        assert!(card.contains("WEBDL-1080p"));
        assert!(card.contains("stalled"));
    }

    #[test]
    fn messages_subtable_present() {
        let card = render_queue_detail(&rich_item(), false);
        assert!(card.contains("Messages"));
        assert!(card.contains("Not an upgrade"));
        assert!(card.contains("Existing file is better"));
    }

    #[test]
    fn progress_empty_without_size() {
        assert_eq!(progress_line(None, Some(10.0)), "");
        assert_eq!(progress_line(Some(0.0), Some(0.0)), "");
        assert!(!progress_line(Some(0.0), Some(0.0)).contains("NaN"));
    }

    #[test]
    fn color_off_has_no_ansi_color_on_does() {
        let plain = render_queue_detail(&rich_item(), false);
        assert!(!plain.contains('\u{1b}'));
        let colored = render_queue_detail(&rich_item(), true);
        assert!(colored.contains('\u{1b}'));
    }

    #[test]
    fn progress_column_table_only() {
        let table = rows(&[item()], crate::output::OutputFormat::Table);
        let csv = rows(&[item()], crate::output::OutputFormat::Csv);
        // item() is size 3.17 GB / sizeleft 0 => 100% done.
        assert_eq!(table[0].len(), 9, "table gains the Progress column");
        assert!(table[0][6].contains("100%"), "Progress sits after Sizeleft");
        assert!(table[0][6].contains('█'), "Progress renders a bar");
        assert_eq!(
            csv[0].len(),
            8,
            "csv keeps the original 8 columns (contract)"
        );
    }

    #[test]
    fn header_widths_match_rows() {
        assert_eq!(TABLE_HEADERS.len(), 9);
        assert_eq!(CSV_HEADERS.len(), 8);
    }
}
