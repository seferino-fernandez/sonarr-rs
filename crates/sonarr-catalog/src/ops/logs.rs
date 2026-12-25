//! Log entries, application log files and update log files.

use serde::Serialize;
use sonarr_core::models::{LogFileResource, LogLevel, LogResourcePagingResource};
use sonarr_core::{Error, SonarrClient};

use super::Page;
use crate::{Operation, Spec};

/// Lists one page of log entries.
pub struct List;

impl Operation for List {
    type Params = Page<Option<LogLevel>>;
    type Output = LogResourcePagingResource;
    const SPEC: Spec = spec! {
        cli: ("logs", "list", "List log entries (paged)"),
        mcp: (
            "sonarr_list_logs",
            "List logs",
            "List application log entries (paged, optionally filtered by minimum level)"
        ),
        policy: READ,
        view: LOG_PAGE,
    };

    async fn call(
        client: &SonarrClient,
        page: Page<Option<LogLevel>>,
    ) -> sonarr_core::Result<Self::Output> {
        client.logs().list(page.paging, page.query).await
    }
}

/// Which log file to read, and how much of it.
#[derive(Clone, Debug, Default)]
pub struct LogFileRequest {
    /// The file to read; the most recently written file when `None`.
    pub filename: Option<String>,
    /// How many lines to keep from the end; the whole file when `None`.
    pub tail: Option<usize>,
}

/// Whose log files to read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    /// Sonarr's own log files.
    #[default]
    App,
    /// The updater's log files.
    Update,
}

/// Lists the log files of one source.
pub struct SourceFiles;

impl Operation for SourceFiles {
    type Params = Source;
    type Output = Vec<LogFileResource>;
    const SPEC: Spec = spec! {
        cli: ("logs", "files", "List available log files"),
        mcp: (
            "sonarr_list_log_files",
            "List log files",
            "List the log files of Sonarr itself (`source: app`, the default) or of its updater (`source: update`); their names are what sonarr_get_log_file reads"
        ),
        policy: READ,
        view: LOG_FILES,
    };

    async fn call(client: &SonarrClient, source: Source) -> sonarr_core::Result<Self::Output> {
        match source {
            Source::App => client.logs().files().await,
            Source::Update => client.logs().update_files().await,
        }
    }
}

/// Reads a log file of one source.
pub struct SourceFile;

impl Operation for SourceFile {
    type Params = (Source, LogFileRequest);
    type Output = LogFileContent;
    const SPEC: Spec = spec! {
        cli: (
            "logs",
            "file",
            "Read a log file (the newest when no filename is given)"
        ),
        mcp: (
            "sonarr_get_log_file",
            "Get log file",
            "Return a log file's text from Sonarr (`source: app`, the default) or its updater (`source: update`): the newest file when `filename` is omitted, and the whole file unless `tail` keeps the last lines. Use `tail` for large files"
        ),
        policy: READ,
        view: LOG_FILE,
    };

    async fn call(
        client: &SonarrClient,
        (source, request): (Source, LogFileRequest),
    ) -> sonarr_core::Result<LogFileContent> {
        read(client, request, source).await
    }
}

async fn read(
    client: &SonarrClient,
    request: LogFileRequest,
    source: Source,
) -> sonarr_core::Result<LogFileContent> {
    let logs = client.logs();
    let filename = if let Some(filename) = request.filename {
        filename
    } else {
        let (files, kind) = match source {
            Source::App => (logs.files().await?, "Log file"),
            Source::Update => (logs.update_files().await?, "Update log file"),
        };
        newest_log_filename(&files)
            .ok_or_else(|| Error::NotFound {
                kind,
                id: "(newest)".to_owned(),
                response: None,
            })?
            .to_owned()
    };
    let download = match source {
        Source::App => logs.file(&filename),
        Source::Update => logs.update_file(&filename),
    };
    let mut bytes = Vec::new();
    download.write_to(&mut bytes).await?;
    let content = String::from_utf8_lossy(&bytes).into_owned();
    Ok(LogFileContent::new(filename, content, request.tail))
}

/// The filename of the most recently written named log file.
///
/// Entries with an absent, null, or empty filename are ignored. An absent
/// write time ranks below every known write time.
#[must_use]
pub fn newest_log_filename(files: &[LogFileResource]) -> Option<&str> {
    files
        .iter()
        .filter_map(|file| {
            let filename = file.filename.as_deref()?;
            (!filename.is_empty()).then_some((filename, file.last_write_time.as_ref()))
        })
        .max_by_key(|(_, time)| *time)
        .map(|(filename, _)| filename)
}

/// A log file's text and the number of lines retained from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct LogFileContent {
    /// The selected log file's name.
    pub filename: String,
    /// The number of lines in the original file.
    pub total_lines: usize,
    /// The number of lines in [`Self::content`].
    pub returned_lines: usize,
    /// Whether lines were omitted from the beginning of the file.
    pub truncated: bool,
    /// The original text or its exact last-line suffix.
    pub content: String,
}

impl LogFileContent {
    /// Retains the last `tail` lines of a log file, or all lines when `tail`
    /// is `None`.
    ///
    /// Line counts follow [`str::lines`]. Retained content preserves the
    /// original line endings and trailing newline.
    #[must_use]
    pub fn new(filename: impl Into<String>, content: String, tail: Option<usize>) -> Self {
        let total_lines = content.lines().count();
        let (content, returned_lines, truncated) = match tail {
            Some(n) if n < total_lines => {
                if n == 0 {
                    (String::new(), 0, true)
                } else {
                    let start = content
                        .split_inclusive('\n')
                        .take(total_lines.saturating_sub(n))
                        .map(str::len)
                        .sum();
                    (content.split_at(start).1.to_owned(), n, true)
                }
            }
            _ => (content, total_lines, false),
        };
        Self {
            filename: filename.into(),
            total_lines,
            returned_lines,
            truncated,
            content,
        }
    }
}
