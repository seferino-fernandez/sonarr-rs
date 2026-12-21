//! System status, tasks, updates, logs, backups and the reference lists.

use schemars::JsonSchema;
use serde::Deserialize;
use sonarr_core::models::{
    BackupId, BackupRestoreResource, LogFileResource, LogLevel, LogResource,
};

use crate::mcp::paging::paging;
use crate::mcp::summaries::{
    ApiInfoSummary, BackupRestoreSummary, BackupSummary, DiskSpaceSummary, HealthSummary,
    IndexerFlagSummary, LanguageSummary, LogFileSummary, LogSummary, RestartSummary,
    ShutdownSummary, SystemStatusSummary, TaskSummary, UpdateSummary,
};
use crate::mcp::{
    IdParams, Invalid, Items, LogSource, McpOperation, Page, PageSize, Projection, Record,
};
use crate::ops::{self, backups, indexer_flags, languages, logs, system};

record_face!(
    system::Status => SystemStatusSummary,
    system::ApiInfo => ApiInfoSummary,
    system::Restart => RestartSummary,
    system::Shutdown => ShutdownSummary,
);
list_face!(
    system::Health => HealthSummary,
    system::DiskSpace => DiskSpaceSummary,
    system::Tasks => TaskSummary,
    system::Updates => UpdateSummary,
    backups::List => BackupSummary,
    languages::List => LanguageSummary,
    indexer_flags::List => IndexerFlagSummary,
);
get_face!(system::Task => TaskSummary);
by_id_face!(backups::Delete);

impl McpOperation for backups::Restore {
    type Args = IdParams<BackupId>;
    type Shape = ();
    type Result = Record<BackupRestoreResource, BackupRestoreSummary>;

    fn params(args: IdParams<BackupId>) -> Result<(backups::RestoreSource, ()), Invalid> {
        Ok((backups::RestoreSource::Backup(args.id), ()))
    }

    fn result(output: BackupRestoreResource, (): ()) -> Self::Result {
        Record::new(output)
    }
}

/// Arguments of `sonarr_list_logs`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LogListArgs {
    /// One-based page number.
    #[serde(default)]
    pub page: Page,
    /// Entries per page.
    #[serde(default)]
    pub page_size: PageSize,
    /// Only entries at this level or more severe.
    #[serde(default)]
    pub level: Option<LogLevel>,
    /// Return whole entries instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

impl McpOperation for logs::List {
    type Args = LogListArgs;
    type Shape = bool;
    type Result = Items<Projection<LogSummary, LogResource>>;

    fn params(args: LogListArgs) -> Result<(ops::Page<Option<LogLevel>>, bool), Invalid> {
        let page = ops::Page {
            paging: paging(args.page, args.page_size, None, None),
            query: args.level,
        };
        Ok((page, args.verbose))
    }

    fn result(output: Self::Output, verbose: bool) -> Self::Result {
        Items::project(output.records.unwrap_or_default(), verbose).paged(
            output.page,
            output.page_size,
            output.total_records,
        )
    }
}

const fn source(source: LogSource) -> logs::Source {
    match source {
        LogSource::App => logs::Source::App,
        LogSource::Update => logs::Source::Update,
    }
}

/// Arguments of `sonarr_list_log_files`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LogFilesArgs {
    /// Whose log files to list.
    #[serde(default)]
    pub source: LogSource,
    /// Return whole entries instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

impl McpOperation for logs::SourceFiles {
    type Args = LogFilesArgs;
    type Shape = bool;
    type Result = Items<Projection<LogFileSummary, LogFileResource>>;

    fn params(args: LogFilesArgs) -> Result<(logs::Source, bool), Invalid> {
        Ok((source(args.source), args.verbose))
    }

    fn result(output: Vec<LogFileResource>, verbose: bool) -> Self::Result {
        Items::project(output, verbose)
    }
}

/// Arguments of `sonarr_get_log_file`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LogFileArgs {
    /// Whose log file to read.
    #[serde(default)]
    pub source: LogSource,
    /// The file's name, from `sonarr_list_log_files`; the newest file when
    /// omitted.
    #[serde(default)]
    pub filename: Option<String>,
    /// Keep only the last lines; the whole file when omitted.
    #[serde(default)]
    pub tail: Option<usize>,
}

impl McpOperation for logs::SourceFile {
    type Args = LogFileArgs;
    type Shape = ();
    type Result = logs::LogFileContent;

    fn params(args: LogFileArgs) -> Result<((logs::Source, logs::LogFileRequest), ()), Invalid> {
        let request = logs::LogFileRequest {
            filename: args.filename,
            tail: args.tail,
        };
        Ok(((source(args.source), request), ()))
    }

    fn result(output: logs::LogFileContent, (): ()) -> Self::Result {
        output
    }
}
