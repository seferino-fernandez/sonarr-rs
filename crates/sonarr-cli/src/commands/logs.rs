//! `sonarr logs`: read log entries and log files.

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::Page;
use sonarr_catalog::ops::logs::{self, LogFileContent, LogFileRequest};
use sonarr_core::SonarrClient;
use sonarr_core::models::{LogFileResource, LogLevel, LogResource};

use crate::output::{self, Outcome, OutputFormat, flat, format, opt};
use crate::utils::paging::{PageArgs, PageMeta};

/// `logs` subcommands.
#[derive(Subcommand)]
pub(crate) enum LogsCommand {
    /// List log entries (paged).
    List {
        #[command(flatten)]
        paging: PageArgs,
        /// Minimum severity: entries at this level and above.
        #[arg(long, value_enum)]
        level: Option<LogLevel>,
    },
    /// List available log files.
    Files {
        /// List update log files instead of application log files.
        #[arg(long)]
        update: bool,
    },
    /// Read a log file (the newest when no filename is given).
    File {
        /// Log filename.
        filename: Option<String>,
        /// Read an update log file instead of an application log file.
        #[arg(long)]
        update: bool,
        /// Return only the last N lines.
        #[arg(long)]
        tail: Option<usize>,
    },
}

/// Runs a `logs` subcommand.
pub(crate) async fn run(
    command: &LogsCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match command {
        LogsCommand::List {
            paging: page_args @ PageArgs {
                page, page_size, ..
            },
            level,
        } => {
            let result = logs::List::call(
                client,
                Page {
                    paging: page_args.to_request(),
                    query: *level,
                },
            )
            .await?;
            let shown = result.records.as_ref().map_or(0, Vec::len);
            let meta = PageMeta::new(*page, *page_size, result.total_records, shown);
            Outcome::paged(meta, move |format, footer, out| {
                render_entries(&result, format, out, footer)
            })
        }
        LogsCommand::Files { update } => {
            let files = logs::SourceFiles::call(client, source(*update)).await?;
            Outcome::list(move |format, out| render_files(&files, format, out))
        }
        LogsCommand::File {
            filename,
            update,
            tail,
        } => {
            let request = LogFileRequest {
                filename: filename.clone(),
                tail: *tail,
            };
            let file = logs::SourceFile::call(client, (source(*update), request)).await?;
            Outcome::detail(move |format, out| output::emit(&file, format, None, out))
        }
    })
}

/// The log files `--update` selects.
const fn source(update: bool) -> logs::Source {
    if update {
        logs::Source::Update
    } else {
        logs::Source::App
    }
}

fn render_entries(
    paging: &sonarr_core::models::LogResourcePagingResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
    page: Option<PageMeta>,
) -> crate::error::Result<()> {
    let items = paging.records.as_ref().map_or(&[][..], Vec::as_slice);
    output::emit(
        &output::Paged::new(
            &RenderEntriesView { items },
            paging.page,
            paging.page_size,
            paging.total_records,
        ),
        output,
        page,
        out,
    )
}

fn render_files(
    items: &[LogFileResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&RenderFilesView { items }, output, None, out)
}

struct RenderEntriesView<'a> {
    items: &'a [LogResource],
}
impl output::Render for RenderEntriesView<'_> {
    type Data = [LogResource];
    fn data(&self) -> &Self::Data {
        self.items
    }
    fn headers(&self, mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let table_headers = ["Time", "Level", "Logger", "Message"];
        let csv_headers = [
            "ID",
            "Time",
            "Level",
            "Logger",
            "Message",
            "Method",
            "Exception Type",
            "Exception",
        ];
        let headers: &[&str] = if mode.is_table() {
            &table_headers
        } else {
            &csv_headers
        };
        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let items = self.items;
        items
            .iter()
            .map(|item| {
                let time = if mode.is_table() {
                    format::datetime_secs_opt(item.time.as_ref())
                } else {
                    format::rfc3339_opt(item.time.as_ref())
                };
                if mode.is_table() {
                    vec![
                        time,
                        flat(item.level.as_ref()),
                        flat(item.logger.as_ref()),
                        flat(item.message.as_ref()),
                    ]
                } else {
                    vec![
                        opt(item.id.as_ref()),
                        time,
                        flat(item.level.as_ref()),
                        flat(item.logger.as_ref()),
                        flat(item.message.as_ref()),
                        flat(item.method.as_ref()),
                        flat(item.exception_type.as_ref()),
                        flat(item.exception.as_ref()),
                    ]
                }
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No log entries.")
    }
}

struct RenderFilesView<'a> {
    items: &'a [LogFileResource],
}
impl output::Render for RenderFilesView<'_> {
    type Data = [LogFileResource];
    fn data(&self) -> &Self::Data {
        self.items
    }
    fn headers(&self, mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let table_headers = ["Filename", "Last Written"];
        let csv_headers = [
            "ID",
            "Filename",
            "Last Write Time",
            "Contents URL",
            "Download URL",
        ];
        let headers: &[&str] = if mode.is_table() {
            &table_headers
        } else {
            &csv_headers
        };
        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let items = self.items;
        items
            .iter()
            .map(|item| {
                let time = if mode.is_table() {
                    format::datetime_opt(item.last_write_time.as_ref())
                } else {
                    format::rfc3339_opt(item.last_write_time.as_ref())
                };
                if mode.is_table() {
                    vec![flat(item.filename.as_ref()), time]
                } else {
                    vec![
                        opt(item.id.as_ref()),
                        flat(item.filename.as_ref()),
                        time,
                        flat(item.contents_url.as_ref()),
                        flat(item.download_url.as_ref()),
                    ]
                }
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No log files.")
    }
}

impl output::Render for LogFileContent {
    type Data = Self;
    fn data(&self) -> &Self {
        self
    }
    fn raw_text(&self) -> Option<&str> {
        Some(&self.content)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use sonarr_core::models::{LogFileResource, LogResource};

    use super::{RenderEntriesView, RenderFilesView};

    fn write_content(mut out: impl Write, content: &str) -> std::io::Result<()> {
        out.write_all(content.as_bytes())?;
        out.flush()
    }

    fn entry_rows(items: &[LogResource], mode: crate::output::OutputFormat) -> Vec<Vec<String>> {
        crate::output::Render::rows(&RenderEntriesView { items }, mode)
    }

    fn file_rows(items: &[LogFileResource], mode: crate::output::OutputFormat) -> Vec<Vec<String>> {
        crate::output::Render::rows(&RenderFilesView { items }, mode)
    }

    fn timestamp() -> jiff::Timestamp {
        "2026-01-14T04:29:53Z".parse().unwrap()
    }

    #[test]
    fn write_content_preserves_trailing_newline() {
        let mut out = Vec::new();
        write_content(&mut out, "first\nsecond\n").unwrap();
        assert_eq!(out, b"first\nsecond\n");
    }

    #[test]
    fn write_content_preserves_no_trailing_newline() {
        let mut out = Vec::new();
        write_content(&mut out, "first\nsecond").unwrap();
        assert_eq!(out, b"first\nsecond");
    }

    #[test]
    fn write_content_preserves_crlf() {
        let mut out = Vec::new();
        write_content(&mut out, "first\r\nsecond\r\n").unwrap();
        assert_eq!(out, b"first\r\nsecond\r\n");
    }

    #[test]
    fn write_content_preserves_empty_content() {
        let mut out = Vec::new();
        write_content(&mut out, "").unwrap();
        assert_eq!(out, b"");
    }

    #[test]
    fn entry_rows_for_table() {
        let item = LogResource {
            time: Some(timestamp()),
            level: Some("WARN".to_owned()),
            logger: Some("Sonarr.Core".to_owned()),
            message: Some("Something happened".to_owned()),
            ..Default::default()
        };
        let row = &entry_rows(&[item], crate::output::OutputFormat::Table)[0];
        let expected_time = timestamp()
            .to_zoned_datetime(jiff::tz::TimeZone::system())
            .strftime("%Y-%m-%d %H:%M:%S")
            .to_string();
        assert_eq!(
            row,
            &[
                expected_time,
                "WARN".to_owned(),
                "Sonarr.Core".to_owned(),
                "Something happened".to_owned()
            ]
        );
    }

    #[test]
    fn entry_rows_for_csv() {
        let item = LogResource {
            id: Some(7),
            time: Some(timestamp()),
            level: Some("Error".to_owned()),
            logger: Some("Sonarr.Core".to_owned()),
            message: Some("failed".to_owned()),
            method: Some("GET".to_owned()),
            exception_type: Some("IOException".to_owned()),
            exception: Some("disk full".to_owned()),
            extra: sonarr_core::models::UnknownFields::default(),
        };
        assert_eq!(
            entry_rows(&[item], crate::output::OutputFormat::Csv)[0],
            [
                "7",
                "2026-01-14T04:29:53Z",
                "Error",
                "Sonarr.Core",
                "failed",
                "GET",
                "IOException",
                "disk full"
            ]
        );
    }

    #[test]
    fn file_rows_for_table_and_csv() {
        let item = LogFileResource {
            id: Some(9),
            filename: Some("sonarr.txt".to_owned()),
            last_write_time: Some(timestamp()),
            contents_url: Some("/log/file/sonarr.txt".to_owned()),
            download_url: Some("/log/file/sonarr.txt?download=true".to_owned()),
            extra: sonarr_core::models::UnknownFields::default(),
        };
        let table = file_rows(
            std::slice::from_ref(&item),
            crate::output::OutputFormat::Table,
        );
        let expected_time = timestamp()
            .to_zoned_datetime(jiff::tz::TimeZone::system())
            .strftime("%Y-%m-%d %H:%M")
            .to_string();
        assert_eq!(table[0], ["sonarr.txt".to_owned(), expected_time]);
        assert_eq!(
            file_rows(&[item], crate::output::OutputFormat::Csv)[0],
            [
                "9",
                "sonarr.txt",
                "2026-01-14T04:29:53Z",
                "/log/file/sonarr.txt",
                "/log/file/sonarr.txt?download=true"
            ]
        );
    }
}
