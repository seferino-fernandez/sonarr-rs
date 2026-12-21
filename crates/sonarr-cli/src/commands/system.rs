//! `sonarr system`: server status, API info, health, disk space, restart and shutdown.

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::system;
use sonarr_core::models::{ApiInfoResource, DatabaseType, SystemResource, TaskResource};
use sonarr_core::{ServerInfo, SonarrClient};

use crate::output::detail::{DetailView, join_present, push_field};
use crate::output::{self, Outcome, OutputFormat, flag, flat, format, opt};

/// Shown in table mode when the instance reports no active health warnings.
const NO_HEALTH_WARNINGS: &str = "No active health warnings.";

/// Shown in table mode when the instance reports no scheduled tasks.
const NO_TASKS: &str = "No scheduled tasks.";

/// Column headers shared by `tasks list` and `tasks get`.
const TASK_HEADERS: [&str; 5] = ["ID", "Name", "Interval", "Last Execution", "Next Execution"];

/// Column headers for `system api-info`.
const API_INFO_HEADERS: [&str; 2] = ["Current", "Deprecated"];

/// `system` subcommands.
#[derive(Subcommand)]
pub(crate) enum SystemCommand {
    /// Show server version and runtime info.
    Status,
    /// Show API info (current/deprecated versions).
    ApiInfo,
    /// Show active health-check warnings.
    Health,
    /// Show free/total space per root folder.
    DiskSpace,
    /// Restart Sonarr. Sonarr answers before it restarts; this does not wait
    /// for it to come back.
    Restart,
    /// Shut Sonarr down. Sonarr answers before it stops.
    Shutdown,
}

/// `tasks` subcommands.
#[derive(Subcommand)]
pub(crate) enum TaskCommand {
    /// List scheduled tasks.
    List,
    /// Show one scheduled task by id.
    Get {
        /// Task id.
        id: sonarr_core::models::TaskId,
    },
}

/// Runs a `system` subcommand. `output` decides whether `status` also asks
/// Sonarr for its API versions, which only the table card shows.
pub(crate) async fn run(
    command: &SystemCommand,
    client: &SonarrClient,
    output: OutputFormat,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match command {
        SystemCommand::Status => return status(client, output).await,
        SystemCommand::ApiInfo => {
            let info = system::ApiInfo::call(client, ()).await?;
            Outcome::detail(move |format, out| render_api_info(&info, format, out))
        }
        SystemCommand::Health => {
            let items = system::Health::call(client, ()).await?;
            let errors = items
                .iter()
                .filter(|item| item.r#type == Some(sonarr_core::models::HealthCheckResult::Error))
                .count();
            let failure =
                (errors > 0).then(|| format!("Sonarr reports {errors} health check error(s)"));
            Outcome::list(move |format, out| render_health(&items, format, out)).checked(failure)
        }
        SystemCommand::DiskSpace => {
            let items = system::DiskSpace::call(client, ()).await?;
            Outcome::list(move |format, out| render_disk_space(&items, format, out))
        }
        SystemCommand::Restart => {
            let response = system::Restart::call(client, ()).await?;
            Outcome::detail(move |format, out| {
                render_flag_response(&response, "Restarting", response.restarting, format, out)
            })
        }
        SystemCommand::Shutdown => {
            let response = system::Shutdown::call(client, ()).await?;
            Outcome::detail(move |format, out| {
                render_flag_response(
                    &response,
                    "Shutting Down",
                    response.shutting_down,
                    format,
                    out,
                )
            })
        }
    })
}

/// Runs a `tasks` subcommand.
pub(crate) async fn run_tasks(
    command: &TaskCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match command {
        TaskCommand::List => {
            let items = system::Tasks::call(client, ()).await?;
            Outcome::list(move |format, out| render_tasks(&items, format, out))
        }
        TaskCommand::Get { id } => {
            let task = system::Task::call(client, *id).await?;
            Outcome::detail(move |format, out| render_task_get(&task, format, out))
        }
    })
}

/// Runs the convenience top-level `sonarr status` (server status).
pub(crate) async fn run_status(
    client: &SonarrClient,
    output: OutputFormat,
) -> crate::error::Result<Outcome<'static>> {
    status(client, output).await
}

/// Prints a response that carries one flag (`restarting`, `shuttingDown`,
/// `restartRequired`): JSON is Sonarr's object; CSV and table print one row
/// under `header`, with Yes/No in table mode.
pub(crate) fn render_flag_response<T: serde::Serialize>(
    response: &T,
    header: &str,
    value: Option<bool>,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(
        &FlagView {
            response,
            header,
            value,
        },
        output,
        None,
        out,
    )
}

/// The single CSV/table row of a flag response: Yes/No in table mode,
/// `true`/`false` otherwise, selected by `mode`.
pub(crate) fn flag_rows(value: Option<bool>, mode: OutputFormat) -> Vec<Vec<String>> {
    vec![vec![flag(value.as_ref(), mode.is_table())]]
}

async fn status(
    client: &SonarrClient,
    output: OutputFormat,
) -> crate::error::Result<Outcome<'static>> {
    let s = system::Status::call(client, ()).await?;
    let server = output.table_context(client.system().server_info()).await;
    Ok(Outcome::detail(move |format, out| {
        output::emit(
            &StatusView {
                s: &s,
                server: server.as_ref(),
            },
            format,
            None,
            out,
        )
    }))
}

/// The single `system api-info` row: the current version and the deprecated
/// versions joined with `, `.
fn api_info_row(info: &ApiInfoResource) -> Vec<String> {
    let deprecated = info
        .deprecated
        .as_ref()
        .map_or_default(|versions| versions.join(", "));
    vec![flat(info.current.as_ref()), deprecated]
}

fn health_rows(items: &[sonarr_core::models::HealthResource]) -> Vec<Vec<String>> {
    items
        .iter()
        .map(|h| {
            vec![
                flat(h.source.as_ref()),
                h.r#type
                    .as_ref()
                    .map_or_default(|t| format::humanize_enum(&t.to_string())),
                flat(h.message.as_ref()),
            ]
        })
        .collect()
}

/// Renders one scheduled task as a detail card.
fn render_task_detail(t: &TaskResource, color: bool) -> String {
    let name = flat(t.name.as_ref());
    let title = if name.is_empty() {
        t.id.map_or_else(String::new, |id| format!("task {id}"))
    } else {
        name
    };
    let mut view = DetailView::new(title);
    if let Some(id) = t.id {
        view.badge(format!("id {id}"));
    }

    let mut schedule: Vec<(String, String)> = Vec::new();
    push_field(&mut schedule, "Task Name", flat(t.task_name.as_ref()));
    push_field(&mut schedule, "Interval", opt(t.interval.as_ref()));
    push_field(
        &mut schedule,
        "Last Execution",
        format::datetime_opt(t.last_execution.as_ref()),
    );
    push_field(
        &mut schedule,
        "Last Start",
        format::datetime_opt(t.last_start_time.as_ref()),
    );
    push_field(
        &mut schedule,
        "Last Duration",
        opt(t.last_duration.as_ref()),
    );
    push_field(
        &mut schedule,
        "Next Execution",
        format::datetime_opt(t.next_execution.as_ref()),
    );
    if !schedule.is_empty() {
        view.fields(None, schedule);
    }

    view.render(color)
}

/// Platform label derived from the OS booleans; `None` when none is set.
fn platform_tag(s: &SystemResource) -> Option<&'static str> {
    if s.is_linux == Some(true) {
        Some("linux")
    } else if s.is_osx == Some(true) {
        Some("macos")
    } else if s.is_windows == Some(true) {
        Some("windows")
    } else {
        None
    }
}

/// `{os_name} {os_version}` with a ` (platform)` suffix when the platform is known.
fn os_line(s: &SystemResource) -> String {
    let base = join_present(&[flat(s.os_name.as_ref()), flat(s.os_version.as_ref())]);
    match platform_tag(s) {
        Some(tag) if !base.is_empty() => format!("{base} ({tag})"),
        _ => base,
    }
}

/// Clean display name for the database engine; `None` when absent.
/// `humanize_enum` would mangle these (`SqLite` -> "Sq Lite"), so map by hand.
fn database_label(db: Option<&DatabaseType>) -> Option<&str> {
    match db {
        Some(DatabaseType::SqLite) => Some("SQLite"),
        Some(DatabaseType::PostgreSql) => Some("PostgreSQL"),
        Some(DatabaseType::Other(raw)) => Some(raw),
        None => None,
    }
}

/// The main `system status` card rows: runtime, OS, database, auth, URL base
/// and the detected API version.
fn status_fields(s: &SystemResource, server: Option<&ServerInfo>) -> Vec<(String, String)> {
    let mut main: Vec<(String, String)> = Vec::new();
    push_field(
        &mut main,
        "Runtime",
        join_present(&[
            flat(s.runtime_name.as_ref()),
            flat(s.runtime_version.as_ref()),
        ]),
    );
    push_field(&mut main, "OS", os_line(s));
    push_field(
        &mut main,
        "Database",
        join_present(&[
            database_label(s.database_type.as_ref())
                .unwrap_or_default()
                .to_string(),
            flat(s.database_version.as_ref()),
        ]),
    );
    push_field(
        &mut main,
        "Auth",
        s.authentication
            .as_ref()
            .map_or_default(|a| format::humanize_enum(&a.to_string())),
    );
    push_field(&mut main, "URL Base", flat(s.url_base.as_ref()));
    push_field(
        &mut main,
        "API Version",
        server
            .and_then(|info| info.api_current.clone())
            .unwrap_or_default(),
    );
    main
}

/// Renders the rich `system status` detail card.
///
/// With detected `server` info, the card gains an `API Version` row when the
/// server's current API version is known, and the v3 deprecation notice
/// follows the card when it applies. `None` renders the card alone.
fn render_status_detail(s: &SystemResource, server: Option<&ServerInfo>, color: bool) -> String {
    let title = {
        let inst = flat(s.instance_name.as_ref());
        if inst.is_empty() {
            flat(s.app_name.as_ref())
        } else {
            inst
        }
    };
    let mut view = DetailView::new(title);

    if let Some(v) = s.version.as_ref() {
        view.badge(format!("v{v}"));
    }
    if s.is_production == Some(true) {
        view.badge("Production");
    } else if s.is_debug == Some(true) {
        view.badge("Debug");
    }
    if s.is_docker == Some(true) {
        view.badge("Docker");
    }

    let main = status_fields(s, server);
    if !main.is_empty() {
        view.fields(None, main);
    }

    let mut paths: Vec<(String, String)> = Vec::new();
    push_field(&mut paths, "App Data", flat(s.app_data.as_ref()));
    push_field(&mut paths, "Startup", flat(s.startup_path.as_ref()));
    if !paths.is_empty() {
        view.fields(Some("Paths"), paths);
    }

    let mut build: Vec<(String, String)> = Vec::new();
    push_field(&mut build, "Branch", flat(s.branch.as_ref()));
    push_field(
        &mut build,
        "Build Time",
        format::datetime_opt(s.build_time.as_ref()),
    );
    if let Some(m) = s.migration_version {
        push_field(&mut build, "Migration", m.to_string());
    }
    push_field(
        &mut build,
        "Started",
        format::datetime_opt(s.start_time.as_ref()),
    );
    if !build.is_empty() {
        view.fields(Some("Build"), build);
    }

    let card = view.render(color);
    match server.and_then(ServerInfo::v3_deprecation_notice) {
        Some(notice) => format!("{card}\n\n{notice}"),
        None => card,
    }
}

fn render_api_info(
    info: &ApiInfoResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&ApiInfoView { info }, output, None, out)
}

fn render_health(
    items: &[sonarr_core::models::HealthResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&HealthView { items }, output, None, out)
}

fn render_disk_space(
    items: &[sonarr_core::models::DiskSpaceResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&DiskSpaceView { items }, output, None, out)
}

fn render_tasks(
    items: &[TaskResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&TasksView { items }, output, None, out)
}

fn render_task_get(
    task: &TaskResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(
        &output::Object {
            value: task,
            view: output::Detail {
                list: TasksView {
                    items: std::slice::from_ref(task),
                },
                card: |color| render_task_detail(task, color),
            },
        },
        output,
        None,
        out,
    )
}

struct ApiInfoView<'a> {
    info: &'a ApiInfoResource,
}
impl output::Render for ApiInfoView<'_> {
    type Data = ApiInfoResource;
    fn data(&self) -> &Self::Data {
        self.info
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers: &[&str] = &API_INFO_HEADERS;
        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        let info = self.info;

        let rows = vec![api_info_row(info)];
        rows
    }
}

struct DiskSpaceView<'a> {
    items: &'a [sonarr_core::models::DiskSpaceResource],
}
impl output::Render for DiskSpaceView<'_> {
    type Data = [sonarr_core::models::DiskSpaceResource];
    fn data(&self) -> &Self::Data {
        self.items
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["Path", "Label", "Free", "Total"];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let items = self.items;
        items
            .iter()
            .map(|d| {
                let (free, total) = if mode.is_table() {
                    (
                        format::bytes_opt(d.free_space.as_ref()),
                        format::bytes_opt(d.total_space.as_ref()),
                    )
                } else {
                    (opt(d.free_space.as_ref()), opt(d.total_space.as_ref()))
                };
                vec![flat(d.path.as_ref()), flat(d.label.as_ref()), free, total]
            })
            .collect()
    }
}

struct TasksView<'a> {
    items: &'a [TaskResource],
}
impl output::Render for TasksView<'_> {
    type Data = [TaskResource];
    fn data(&self) -> &Self::Data {
        self.items
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers: &[&str] = &TASK_HEADERS;
        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let items = self.items;
        items
            .iter()
            .map(|t| {
                let (last, next) = if mode.is_table() {
                    (
                        format::datetime_opt(t.last_execution.as_ref()),
                        format::datetime_opt(t.next_execution.as_ref()),
                    )
                } else {
                    (
                        format::rfc3339_opt(t.last_execution.as_ref()),
                        format::rfc3339_opt(t.next_execution.as_ref()),
                    )
                };
                vec![
                    opt(t.id.as_ref()),
                    flat(t.name.as_ref()),
                    opt(t.interval.as_ref()),
                    last,
                    next,
                ]
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some(NO_TASKS)
    }
}

struct FlagView<'a, T> {
    response: &'a T,
    header: &'a str,
    value: Option<bool>,
}
impl<T: serde::Serialize> output::Render for FlagView<'_, T> {
    type Data = T;
    fn data(&self) -> &T {
        self.response
    }
    fn headers(&self, __mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        vec![self.header.into()]
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        flag_rows(self.value, mode)
    }
}
struct StatusView<'a> {
    s: &'a SystemResource,
    server: Option<&'a ServerInfo>,
}
impl output::Render for StatusView<'_> {
    type Data = SystemResource;
    fn data(&self) -> &Self::Data {
        self.s
    }
    fn headers(&self, __mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        ["App", "Instance", "Version", "OS", "Runtime"]
            .into_iter()
            .map(Into::into)
            .collect()
    }
    fn rows(&self, __mode: OutputFormat) -> Vec<Vec<String>> {
        let s = self.s;
        vec![vec![
            flat(s.app_name.as_ref()),
            flat(s.instance_name.as_ref()),
            flat(s.version.as_ref()),
            flat(s.os_name.as_ref()),
            flat(s.runtime_version.as_ref()),
        ]]
    }
    fn detail(&self, color: bool) -> crate::error::Result<Option<String>> {
        Ok(Some(render_status_detail(self.s, self.server, color)))
    }
}
struct HealthView<'a> {
    items: &'a [sonarr_core::models::HealthResource],
}
impl output::Render for HealthView<'_> {
    type Data = [sonarr_core::models::HealthResource];
    fn data(&self) -> &Self::Data {
        self.items
    }
    fn headers(&self, __mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        ["Source", "Type", "Message"]
            .into_iter()
            .map(Into::into)
            .collect()
    }
    fn rows(&self, __mode: OutputFormat) -> Vec<Vec<String>> {
        health_rows(self.items)
    }
    fn empty_message(&self) -> Option<&str> {
        Some(NO_HEALTH_WARNINGS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonarr_core::models::{DiskSpaceResource, HealthResource};

    /// Table-mode body for health: `Some(message)` empty-state when there are no
    /// rows, `None` to render the populated table.
    fn health_table_body(rows: &[Vec<String>]) -> Option<&'static str> {
        if rows.is_empty() {
            Some(NO_HEALTH_WARNINGS)
        } else {
            None
        }
    }

    /// Builds disk-space rows via `Render::rows`: IEC Free/Total bytes in table
    /// mode, raw decimal bytes in CSV (preserves the scripting contract).
    fn disk_space_rows(items: &[DiskSpaceResource], mode: OutputFormat) -> Vec<Vec<String>> {
        output::Render::rows(&DiskSpaceView { items }, mode)
    }

    /// Builds task rows via `Render::rows`: formatted timestamps in table mode,
    /// RFC 3339 in CSV (preserves the scripting contract).
    fn task_rows(items: &[TaskResource], mode: OutputFormat) -> Vec<Vec<String>> {
        output::Render::rows(&TasksView { items }, mode)
    }

    #[test]
    fn disk_space_rows_humanize_sizes() {
        let disk = DiskSpaceResource {
            path: Some("/data".to_string()),
            label: Some(String::new()),
            free_space: Some(12_561_165_582_336),
            total_space: Some(20_000_000_000_000),
            ..Default::default()
        };
        let built = disk_space_rows(&[disk], OutputFormat::Table);
        assert_eq!(built[0][0], "/data");
        assert_eq!(built[0][1], "");
        assert!(
            built[0][2].ends_with("TiB"),
            "free humanized: {}",
            built[0][2]
        );
        assert!(
            built[0][3].ends_with("TiB"),
            "total humanized: {}",
            built[0][3]
        );
    }

    #[test]
    fn disk_space_rows_raw_for_csv() {
        let disk = DiskSpaceResource {
            path: Some("/data".to_string()),
            label: Some(String::new()),
            free_space: Some(12_561_165_582_336),
            total_space: Some(20_000_000_000_000),
            ..Default::default()
        };
        let built = disk_space_rows(&[disk], OutputFormat::Csv);
        assert_eq!(built[0][2], "12561165582336");
        assert_eq!(built[0][3], "20000000000000");
    }

    #[test]
    fn task_rows_raw_for_csv_humanized_for_table() {
        let task = TaskResource {
            id: Some(crate::utils::test_ids::id(7)),
            name: Some("RSS Sync".to_string()),
            interval: Some(15),
            last_execution: Some("2026-01-14T04:29:53Z".parse::<jiff::Timestamp>().unwrap()),
            ..Default::default()
        };
        let raw = task_rows(std::slice::from_ref(&task), OutputFormat::Csv);
        assert_eq!(raw[0][0], "7");
        assert_eq!(raw[0][1], "RSS Sync");
        assert_eq!(raw[0][2], "15");
        assert_eq!(raw[0][3], "2026-01-14T04:29:53Z");
        assert_eq!(raw[0][4], "");
        let table = task_rows(std::slice::from_ref(&task), OutputFormat::Table);
        assert_eq!(table[0][3].len(), 16, "humanized: {}", table[0][3]);
        assert_eq!(table[0][4], "");
    }

    #[test]
    fn health_empty_state_message() {
        assert_eq!(health_table_body(&[]), Some(NO_HEALTH_WARNINGS));
        assert_eq!(health_table_body(&[vec!["x".to_string()]]), None);
    }

    #[test]
    fn health_rows_one_per_item_regardless_of_wiki_url() {
        let items: Vec<HealthResource> = serde_json::from_value(serde_json::json!([
            {
                "id": 1,
                "source": "IndexerStatusCheck",
                "type": "warning",
                "message": "Indexers unavailable due to failures",
                "wikiUrl": "https://wiki.servarr.com/sonarr/system#indexers-are-unavailable"
            },
            {
                "id": 2,
                "source": "UpdateCheck",
                "type": "notice",
                "message": "Unable to check for updates",
                "wikiUrl": null
            },
            {
                "id": 3,
                "source": "RootFolderCheck",
                "type": "error",
                "message": "Missing root folder"
            }
        ]))
        .unwrap();
        let rows = health_rows(&items);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0][0], "IndexerStatusCheck");
        assert_eq!(rows[0][2], "Indexers unavailable due to failures");
        assert_eq!(rows[1][0], "UpdateCheck");
        assert_eq!(rows[2][0], "RootFolderCheck");
    }

    use sonarr_core::models::AuthenticationType;

    /// A representative, fully-populated status resource.
    fn full_status() -> SystemResource {
        SystemResource {
            app_name: Some("Sonarr".to_string()),
            instance_name: Some("Sonarr".to_string()),
            version: Some("4.0.18.2971".to_string()),
            is_production: Some(true),
            is_debug: Some(false),
            is_docker: Some(true),
            is_linux: Some(true),
            runtime_name: Some(".NET".to_string()),
            runtime_version: Some("6.0.36".to_string()),
            os_name: Some("ubuntu".to_string()),
            os_version: Some("22.04".to_string()),
            database_type: Some(DatabaseType::PostgreSql),
            database_version: Some("16.2".to_string()),
            authentication: Some(AuthenticationType::Forms),
            url_base: Some("/sonarr".to_string()),
            app_data: Some("/config".to_string()),
            startup_path: Some("/app/sonarr/bin".to_string()),
            branch: Some("main".to_string()),
            build_time: Some("2026-06-15T10:00:00Z".parse::<jiff::Timestamp>().unwrap()),
            migration_version: Some(214),
            start_time: Some("2026-06-20T14:30:00Z".parse::<jiff::Timestamp>().unwrap()),
            ..Default::default()
        }
    }

    #[test]
    fn status_detail_renders_title_badges_and_groups() {
        let out = render_status_detail(&full_status(), None, false);
        assert!(!out.contains('\u{1b}'), "no ANSI when color is off");
        assert!(!out.contains("Debug"), "debug badge absent: {out}");
        // Datetime labels are checked, but their values are local-tz-dependent.
        for (needle, what) in [
            ("Sonarr", "title"),
            ("v4.0.18.2971", "version badge"),
            ("Production", "production badge"),
            ("Docker", "docker badge"),
            (".NET 6.0.36", "runtime"),
            ("ubuntu 22.04 (linux)", "os line"),
            ("PostgreSQL 16.2", "database"),
            ("Forms", "auth"),
            ("/sonarr", "url base"),
            ("Paths", "paths heading"),
            ("/config", "app data"),
            ("Build", "build heading"),
            ("main", "branch"),
            ("Migration", "migration label"),
            ("214", "migration value"),
            ("Build Time", "build time label"),
            ("Started", "started label"),
        ] {
            assert!(out.contains(needle), "{what}: {out}");
        }
    }

    #[test]
    fn status_detail_omits_empty_fields_and_groups() {
        let sparse = SystemResource {
            version: Some("4.0.0".to_string()),
            ..Default::default()
        };
        let out = render_status_detail(&sparse, None, false);
        assert!(out.contains("v4.0.0"), "version badge present: {out}");
        assert!(!out.contains("Paths"), "no empty Paths group: {out}");
        assert!(!out.contains("Build"), "no empty Build group: {out}");
        assert!(!out.contains("Runtime"), "no empty Runtime field: {out}");
        assert!(!out.contains("Auth"), "no empty Auth field: {out}");
        assert!(!out.contains("Production"), "no production badge: {out}");
    }

    /// Server info as `server_info()` builds it from a `GET /api` body.
    fn server_info(current: Option<&str>, deprecated: &[&str]) -> ServerInfo {
        ServerInfo {
            app_version: Some("4.0.18.2971".to_string()),
            api_current: current.map(str::to_string),
            api_deprecated: deprecated.iter().map(|v| (*v).to_string()).collect(),
        }
    }

    const V3_NOTICE: &str =
        "Server prefers API v5; v3, which sonarr-rs uses, is deprecated on this server.";

    #[test]
    fn status_detail_shows_the_current_api_and_notice_for_a_v5_preferring_server() {
        let info = server_info(Some("v5"), &["v3"]);
        let out = render_status_detail(&full_status(), Some(&info), false);
        assert!(
            is_match_line(&out, "API Version", "v5"),
            "api version row: {out}"
        );
        assert!(
            out.ends_with(&format!("\n\n{V3_NOTICE}")),
            "notice below the card: {out}"
        );
    }

    #[test]
    fn status_detail_shows_the_current_api_without_notice_for_a_v3_current_server() {
        let info = server_info(Some("v3"), &[]);
        let out = render_status_detail(&full_status(), Some(&info), false);
        assert!(
            is_match_line(&out, "API Version", "v3"),
            "api version row: {out}"
        );
        assert!(!out.contains("deprecated"), "no notice: {out}");
    }

    #[test]
    fn status_detail_without_detection_matches_the_plain_card() {
        let plain = render_status_detail(&full_status(), None, false);
        assert!(
            !plain.contains("API Version"),
            "no api version row: {plain}"
        );
        assert!(!plain.contains("deprecated"), "no notice: {plain}");
        // Detection that reached the server but could not read `GET /api`
        // renders exactly like no detection at all.
        let unknown = server_info(None, &["v3"]);
        assert_eq!(
            render_status_detail(&full_status(), Some(&unknown), false),
            plain
        );
    }

    /// True when `out` has a field line with `label` followed by `value`.
    fn is_match_line(out: &str, label: &str, value: &str) -> bool {
        out.lines().any(|line| {
            line.trim_start()
                .strip_prefix(label)
                .is_some_and(|rest| rest.trim() == value)
        })
    }

    #[test]
    fn api_info_row_joins_deprecated_versions() {
        let info: ApiInfoResource =
            serde_json::from_value(serde_json::json!({"current": "v5", "deprecated": ["v3"]}))
                .unwrap();
        assert_eq!(api_info_row(&info), vec!["v5", "v3"]);
        let v3_info: ApiInfoResource =
            serde_json::from_value(serde_json::json!({"current": "v3", "deprecated": []})).unwrap();
        assert_eq!(api_info_row(&v3_info), vec!["v3", ""]);
    }

    #[test]
    fn status_detail_color_emits_ansi_only_when_enabled() {
        assert!(render_status_detail(&full_status(), None, true).contains('\u{1b}'));
        assert!(!render_status_detail(&full_status(), None, false).contains('\u{1b}'));
    }

    #[test]
    fn database_label_maps_known_engines() {
        assert_eq!(database_label(Some(&DatabaseType::SqLite)), Some("SQLite"));
        assert_eq!(
            database_label(Some(&DatabaseType::PostgreSql)),
            Some("PostgreSQL")
        );
        assert_eq!(database_label(None), None);
    }

    #[test]
    fn database_label_shows_an_unrecognized_engine_raw() {
        assert_eq!(
            database_label(Some(&DatabaseType::Other("mariaDb".to_owned()))),
            Some("mariaDb")
        );
    }

    #[test]
    fn platform_tag_selects_from_os_booleans() {
        let linux = SystemResource {
            is_linux: Some(true),
            ..Default::default()
        };
        let osx = SystemResource {
            is_osx: Some(true),
            ..Default::default()
        };
        let win = SystemResource {
            is_windows: Some(true),
            ..Default::default()
        };
        assert_eq!(platform_tag(&linux), Some("linux"));
        assert_eq!(platform_tag(&osx), Some("macos"));
        assert_eq!(platform_tag(&win), Some("windows"));
        assert_eq!(platform_tag(&SystemResource::default()), None);
    }
}
