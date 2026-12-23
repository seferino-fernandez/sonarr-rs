//! What every command of the catalogue prints, as a table, CSV and JSON,
//! against a Sonarr with nothing in it and one with a record of everything.

use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use serde_json::{Value, json};
use sonarr_catalog::{Operation, Visitor, visit};
use sonarr_cli::Stdio;
use sonarr_core::Method;
use sonarr_core::env::MapEnv;
use sonarr_core::testing::{Canned, InMemory};

use crate::common::memory;
use crate::common::{Stdin, client_for, fixture, run as common_run};

/// One command run in every format.
struct Row {
    /// The command path, such as `series list`.
    path: &'static str,
    /// The arguments after the path.
    args: &'static [&'static str],
    /// What the command reads on standard input, named by fixture.
    stdin: Option<&'static str>,
}

const fn row(path: &'static str, args: &'static [&'static str]) -> Row {
    Row {
        path,
        args,
        stdin: None,
    }
}

/// A command that reads the fixture `stdin` as its `-` source.
const fn piped(path: &'static str, args: &'static [&'static str], stdin: &'static str) -> Row {
    Row {
        path,
        args,
        stdin: Some(stdin),
    }
}

/// Every command of the catalogue, with arguments that make it send its
/// requests.
const ROWS: &[Row] = &[
    row("calendar list", &[]),
    row("system status", &[]),
    row("series list", &[]),
    row("series get", &["1"]),
    row("series lookup", &["breaking"]),
    row(
        "series add",
        &[
            "tvdb:79126",
            "--quality-profile-id",
            "1",
            "--root-folder",
            "/tv",
        ],
    ),
    piped("series update", &["-", "--move-files"], "v3/series"),
    row("series monitor", &["1", "true"]),
    piped("series season-pass", &["-"], "season_pass"),
    row("series delete", &["1"]),
    row("series bulk-edit", &["--ids", "1,2", "--monitored", "true"]),
    row("series bulk-delete", &["--ids", "1,2"]),
    row("series rename-preview", &["--series-id", "1"]),
    row("episodes list", &["--series-id", "1"]),
    row("episodes get", &["1"]),
    row("episodes monitor", &["--episode-ids", "1,2", "true"]),
    row("episode-files list", &["--series-id", "1"]),
    row("episode-files get", &["1"]),
    piped("episode-files update", &["-"], "v3/episode_file"),
    piped("episode-files bulk-edit", &["-"], "episode_file_bulk"),
    row("episode-files delete", &["1"]),
    row("episode-files bulk-delete", &["--ids", "1,2"]),
    row("system api-info", &[]),
    row("system health", &[]),
    row("system disk-space", &[]),
    row("system restart", &[]),
    row("system shutdown", &[]),
    row("tasks list", &[]),
    row("tasks get", &["1"]),
    row("logs list", &[]),
    row("logs files", &[]),
    row("logs file", &["sonarr.txt"]),
    row("quality-profiles list", &[]),
    row("quality-profiles get", &["1"]),
    piped("quality-profiles create", &["-"], "v3/quality_profile"),
    piped("quality-profiles update", &["-"], "v3/quality_profile"),
    row("quality-profiles delete", &["1"]),
    row("quality-profiles schema", &[]),
    row("language-profiles list", &[]),
    row("language-profiles get", &["1"]),
    row("root-folders list", &[]),
    row("root-folders get", &["1"]),
    row("root-folders create", &["/tv"]),
    row("root-folders delete", &["1"]),
    row("tags list", &[]),
    row("tags get", &["1"]),
    row("tags create", &["weekly"]),
    row("tags delete", &["1"]),
    row("tags details", &[]),
    row("tags detail", &["1"]),
    row("tags update", &["1", "--label", "weekly"]),
    row("backups list", &[]),
    row("backups delete", &["1"]),
    row("backups restore", &["1"]),
    row("updates list", &[]),
    row("languages list", &[]),
    row("indexer-flags list", &[]),
    row("wanted missing", &[]),
    row("wanted cutoff", &[]),
    row("queue list", &[]),
    row("queue status", &[]),
    row("queue get", &["1"]),
    row("queue grab", &["1"]),
    row("queue bulk-grab", &["1", "2"]),
    row("queue delete", &["1"]),
    row("queue bulk-delete", &["--ids", "1,2"]),
    row("history list", &[]),
    row("history series", &["1"]),
    row("history retry", &["1"]),
    row("blocklist list", &[]),
    row("blocklist delete", &["1"]),
    row("blocklist clear", &[]),
    row("commands list", &[]),
    row("commands get", &["1"]),
    row("commands cancel", &["1"]),
    row("commands series-search", &["--series-id", "1"]),
    row("commands episode-search", &["--episode-ids", "1,2"]),
    row(
        "commands season-search",
        &["--series-id", "1", "--season", "1"],
    ),
    row("commands missing-search", &[]),
    row("commands cutoff-search", &[]),
    row("commands refresh", &[]),
    row("commands rescan", &[]),
    row("commands rss-sync", &[]),
    row("commands rename", &["--series-id", "1"]),
    row("commands run", &["RssSync"]),
    row("releases search", &["--episode-id", "1"]),
    row(
        "releases grab",
        &["--guid", "release-guid", "--indexer-id", "1"],
    ),
    row("releases parse", &["Show.S01E01.720p.HDTV-GROUP"]),
    row("manual-import list", &["--folder", "/downloads"]),
    piped(
        "manual-import reprocess",
        &["-"],
        "manual_import_candidates",
    ),
    piped(
        "manual-import commit",
        &["--file", "-", "--import-mode", "move"],
        "manual_import_files",
    ),
    row("indexers list", &[]),
    row("indexers get", &["1"]),
    row("indexers schema", &[]),
    piped("indexers create", &["-"], "v3/indexer"),
    piped("indexers update", &["-"], "v3/indexer"),
    row("indexers bulk-edit", &["--ids", "1,2", "--priority", "10"]),
    row("indexers bulk-delete", &["--ids", "1,2"]),
    row("indexers test", &["1"]),
    row("indexers test-all", &[]),
    row("indexers delete", &["1"]),
    row("download-clients list", &[]),
    row("download-clients get", &["1"]),
    row("download-clients schema", &[]),
    piped("download-clients create", &["-"], "v3/download_client"),
    piped("download-clients update", &["-"], "v3/download_client"),
    row(
        "download-clients bulk-edit",
        &["--ids", "1,2", "--priority", "10"],
    ),
    row("download-clients bulk-delete", &["--ids", "1,2"]),
    row("download-clients test", &["1"]),
    row("download-clients test-all", &[]),
    row("download-clients delete", &["1"]),
    row("notifications list", &[]),
    row("notifications get", &["1"]),
    row("notifications schema", &[]),
    piped("notifications create", &["-"], "v3/notification"),
    piped("notifications update", &["-"], "v3/notification"),
    row("notifications test", &["1"]),
    row("notifications test-all", &[]),
    row("notifications delete", &["1"]),
    row("import-lists list", &[]),
    row("import-lists get", &["1"]),
    row("import-lists schema", &[]),
    piped("import-lists create", &["-"], "v3/import_list_trakt"),
    piped("import-lists update", &["-"], "v3/import_list_trakt"),
    row(
        "import-lists bulk-edit",
        &["--ids", "1,2", "--enable-automatic-add", "true"],
    ),
    row("import-lists bulk-delete", &["--ids", "1,2"]),
    row("import-lists test", &["1"]),
    row("import-lists test-all", &[]),
    row("import-lists delete", &["1"]),
    row("metadata list", &[]),
    row("metadata get", &["1"]),
    row("metadata schema", &[]),
    piped("metadata create", &["-"], "v3/metadata"),
    piped("metadata update", &["-"], "v3/metadata"),
    row("metadata test", &["1"]),
    row("metadata test-all", &[]),
    row("metadata delete", &["1"]),
    row("exclusions list", &[]),
    row("exclusions get", &["1"]),
    piped("exclusions create", &["-"], "v3/import_list_exclusion"),
    piped("exclusions update", &["-"], "v3/import_list_exclusion"),
    row("exclusions delete", &["1"]),
    row("exclusions bulk-delete", &["--ids", "1,2"]),
    row("custom-formats list", &[]),
    row("custom-formats get", &["1"]),
    row("custom-formats schema", &[]),
    piped("custom-formats create", &["-"], "v3/custom_format"),
    piped("custom-formats update", &["-"], "v3/custom_format"),
    row("custom-formats delete", &["1"]),
    row(
        "custom-formats bulk-edit",
        &[
            "--ids",
            "1,2",
            "--include-custom-format-when-renaming",
            "true",
        ],
    ),
    row("custom-formats bulk-delete", &["--ids", "1,2"]),
    row("auto-tagging list", &[]),
    row("auto-tagging get", &["1"]),
    row("auto-tagging schema", &[]),
    piped("auto-tagging create", &["-"], "v3/auto_tagging"),
    piped("auto-tagging update", &["-"], "v3/auto_tagging"),
    row("auto-tagging delete", &["1"]),
    row("remote-path-mappings list", &[]),
    row("remote-path-mappings get", &["1"]),
    row(
        "remote-path-mappings create",
        &[
            "--host",
            "nas",
            "--remote-path",
            "/data/",
            "--local-path",
            "/mnt/",
        ],
    ),
    row(
        "remote-path-mappings update",
        &[
            "1",
            "--host",
            "nas",
            "--remote-path",
            "/data/",
            "--local-path",
            "/mnt/",
        ],
    ),
    row("remote-path-mappings delete", &["1"]),
    row("settings get naming", &[]),
    piped("settings update naming", &["-"], "v3/naming_config"),
    row("settings naming-examples", &[]),
    row("settings get media-management", &[]),
    piped(
        "settings update media-management",
        &["-"],
        "v3/media_management_config",
    ),
    row("settings get indexer", &[]),
    piped("settings update indexer", &["-"], "v3/indexer_config"),
    row("settings get download-client", &[]),
    piped(
        "settings update download-client",
        &["-"],
        "v3/download_client_config",
    ),
    row("settings get import-list", &[]),
    piped(
        "settings update import-list",
        &["-"],
        "v3/import_list_config",
    ),
    row("delay-profiles list", &[]),
    row("delay-profiles get", &["1"]),
    piped("delay-profiles create", &["-"], "v3/delay_profile"),
    piped("delay-profiles update", &["-"], "v3/delay_profile"),
    row("delay-profiles delete", &["1"]),
    row("delay-profiles reorder", &["1"]),
    row("release-profiles list", &[]),
    row("release-profiles get", &["1"]),
    piped("release-profiles create", &["-"], "v3/release_profile"),
    piped("release-profiles update", &["-"], "v3/release_profile"),
    row("release-profiles delete", &["1"]),
    row("quality-definitions list", &[]),
    row("quality-definitions get", &["1"]),
    piped("quality-definitions update", &["-"], "quality_definition"),
    piped(
        "quality-definitions bulk-edit",
        &["-"],
        "v3/quality_definitions",
    ),
    row("quality-definitions limits", &[]),
    #[cfg(feature = "v5")]
    piped("series season-update", &["1", "-"], "v5/season"),
    #[cfg(feature = "v5")]
    row("history season", &["1", "1"]),
    #[cfg(feature = "v5")]
    row("history episode", &["1"]),
    #[cfg(feature = "v5")]
    row("statistics get", &[]),
    #[cfg(feature = "v5")]
    row("releases decisions", &["--episode-id", "1"]),
];

/// What Sonarr holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Library {
    /// Nothing: every list and page is empty, a single resource has no
    /// fields set, a provider test passes and a restart or shutdown answers
    /// no flag.
    Empty,
    /// One record of everything; a provider test reports a failure and a
    /// restart or shutdown sets its flag.
    Populated,
}

/// One answer's body.
enum Body {
    Json(Value),
    /// An empty `200`, as Sonarr sends for a delete or a queued action.
    Nothing,
    Text(&'static str),
    /// `GET /api` from a Sonarr v5 server.
    Root,
    /// A `400` listing validation failures.
    Failures(Value),
}

impl Body {
    fn canned(&self) -> Canned {
        match self {
            Self::Json(body) => Canned::json(200, body),
            Self::Nothing => Canned::text(200, ""),
            Self::Text(text) => Canned::text(200, *text),
            Self::Root => Canned::json(200, &fixture("v3", "api_info_v5_current"))
                .header("X-Application-Version", "5.0.0.3001"),
            Self::Failures(failures) => Canned::json(400, failures),
        }
    }
}

/// `fixture` as a page holding it, or no records when `library` is empty.
fn page(library: Library, item: Value) -> Value {
    let records = match library {
        Library::Empty => vec![],
        Library::Populated => vec![item],
    };
    json!({
        "page": 1,
        "pageSize": 50,
        "sortKey": "id",
        "sortDirection": "ascending",
        "totalRecords": records.len(),
        "records": records,
    })
}

/// `items`, or none when `library` is empty.
fn list(library: Library, items: Value) -> Value {
    match library {
        Library::Empty => json!([]),
        Library::Populated => items,
    }
}

/// The fixture `name`, `v3` or `v5` and its file name, such as `v3/tag`.
fn named(name: &str) -> Value {
    let (version, file) = name.split_once('/').unwrap_or(("v3", name));
    fixture(version, file)
}

/// Bodies the commands read on standard input that no answer holds.
fn input(name: &str) -> Value {
    match name {
        "season_pass" => json!({
            "series": [{"id": 1, "monitored": true}],
            "monitoringOptions": {"monitor": "all"}
        }),
        "episode_file_bulk" => json!([named("v3/episode_file")]),
        "manual_import_candidates" => json!([named("v3/manual_import_candidate")]),
        "manual_import_files" => json!([{
            "path": "/downloads/Show.S01E01.mkv",
            "seriesId": 1,
            "episodeIds": [1],
            "quality": {"quality": {"id": 4, "name": "HDTV-720p"}},
            "languages": [{"id": 1, "name": "English"}]
        }]),
        "quality_definition" => named("v3/quality_definitions")
            .get(0)
            .cloned()
            .unwrap_or_default(),
        other => named(other),
    }
}

/// The provider fixture each provider command group answers with.
fn provider(path: &str) -> Option<&'static str> {
    let group = path.split(' ').next().unwrap_or_default();
    Some(match group {
        "indexers" => "v3/indexer",
        "download-clients" => "v3/download_client",
        "notifications" => "v3/notification",
        "import-lists" => "v3/import_list_trakt",
        "metadata" => "v3/metadata",
        _ => return None,
    })
}

/// Every answer a command of `path` may need, by method and route.
#[expect(clippy::too_many_lines, reason = "one line per Sonarr route")]
fn answers(path: &str, library: Library) -> Vec<(Method, &'static str, Body)> {
    use Body::{Failures, Json, Nothing, Root, Text};
    use Library::Populated;
    let flag = |name: &str| match library {
        Library::Empty => Json(json!({})),
        Populated => Json(json!({name: true})),
    };
    let one = |name: &str| list(library, json!([named(name)]));
    let all = |name: &str| list(library, named(name));
    let whole = |name: &str| Json(named(name));
    // An empty Sonarr answers a single resource with no fields set.
    let detail = |name: &str| match library {
        Library::Empty => Json(json!({})),
        Populated => Json(named(name)),
    };
    let paged = |name: &str| Json(page(library, named(name)));
    let pages = |name: &str| {
        let mut page = named(name);
        if let (Library::Empty, Some(object)) = (library, page.as_object_mut()) {
            object.insert("records".to_owned(), json!([]));
            object.insert("totalRecords".to_owned(), json!(0));
        }
        Json(page)
    };
    let mut answers = vec![
        (Method::GET, "/api", Root),
        (Method::GET, "/api/v3/calendar", Json(all("v3/calendar"))),
        (Method::GET, "/api/v3/series", Json(one("v3/series"))),
        (Method::GET, "/api/v3/series/{id}", detail("v3/series")),
        (Method::GET, "/api/v3/series/lookup", Json(one("v3/series"))),
        (Method::POST, "/api/v3/series", whole("v3/series")),
        (Method::PUT, "/api/v3/series/{id}", whole("v3/series")),
        (Method::POST, "/api/v3/seasonpass", Nothing),
        (Method::DELETE, "/api/v3/series/{id}", Nothing),
        (Method::PUT, "/api/v3/series/editor", Json(one("v3/series"))),
        (Method::DELETE, "/api/v3/series/editor", Nothing),
        (
            Method::GET,
            "/api/v3/rename",
            Json(all("v3/rename_preview")),
        ),
        (Method::GET, "/api/v3/episode", Json(one("v3/episode"))),
        (Method::GET, "/api/v3/episode/{id}", detail("v3/episode")),
        (Method::PUT, "/api/v3/episode/monitor", Nothing),
        (
            Method::GET,
            "/api/v3/episodefile",
            Json(one("v3/episode_file")),
        ),
        (
            Method::GET,
            "/api/v3/episodefile/{id}",
            detail("v3/episode_file"),
        ),
        (
            Method::PUT,
            "/api/v3/episodefile/{id}",
            whole("v3/episode_file"),
        ),
        (
            Method::PUT,
            "/api/v3/episodefile/bulk",
            Json(one("v3/episode_file")),
        ),
        (Method::DELETE, "/api/v3/episodefile/{id}", Nothing),
        (Method::DELETE, "/api/v3/episodefile/bulk", Nothing),
        (
            Method::GET,
            "/api/v3/system/status",
            detail("v3/system_status"),
        ),
        (Method::GET, "/api/v3/health", Json(all("v3/health"))),
        (Method::GET, "/api/v3/diskspace", Json(one("v3/disk_space"))),
        (Method::POST, "/api/v3/system/restart", flag("restarting")),
        (
            Method::POST,
            "/api/v3/system/shutdown",
            flag("shuttingDown"),
        ),
        (Method::GET, "/api/v3/system/task", Json(one("v3/task"))),
        (Method::GET, "/api/v3/system/task/{id}", detail("v3/task")),
        (Method::GET, "/api/v3/log", pages("v3/log_page")),
        (Method::GET, "/api/v3/log/file", Json(one("v3/log_file"))),
        (
            Method::GET,
            "/api/v3/log/file/{filename}",
            Text(if library == Populated {
                "2026-01-14 04:29:53.0|Info|Bootstrap|Starting Sonarr\n"
            } else {
                ""
            }),
        ),
        (
            Method::GET,
            "/api/v3/qualityprofile",
            Json(one("v3/quality_profile")),
        ),
        (
            Method::GET,
            "/api/v3/qualityprofile/{id}",
            detail("v3/quality_profile"),
        ),
        (
            Method::POST,
            "/api/v3/qualityprofile",
            whole("v3/quality_profile"),
        ),
        (
            Method::PUT,
            "/api/v3/qualityprofile/{id}",
            whole("v3/quality_profile"),
        ),
        (Method::DELETE, "/api/v3/qualityprofile/{id}", Nothing),
        (
            Method::GET,
            "/api/v3/qualityprofile/schema",
            detail("v3/quality_profile"),
        ),
        (
            Method::GET,
            "/api/v3/languageprofile",
            Json(one("v3/language_profile")),
        ),
        (
            Method::GET,
            "/api/v3/languageprofile/{id}",
            detail("v3/language_profile"),
        ),
        (
            Method::GET,
            "/api/v3/rootfolder",
            Json(one("v3/root_folder")),
        ),
        (
            Method::GET,
            "/api/v3/rootfolder/{id}",
            detail("v3/root_folder"),
        ),
        (Method::POST, "/api/v3/rootfolder", whole("v3/root_folder")),
        (Method::DELETE, "/api/v3/rootfolder/{id}", Nothing),
        (Method::GET, "/api/v3/tag", Json(one("v3/tag"))),
        (Method::GET, "/api/v3/tag/{id}", detail("v3/tag")),
        (Method::POST, "/api/v3/tag", whole("v3/tag")),
        (Method::PUT, "/api/v3/tag/{id}", whole("v3/tag")),
        (Method::DELETE, "/api/v3/tag/{id}", Nothing),
        (
            Method::GET,
            "/api/v3/tag/detail",
            Json(one("v3/tag_detail")),
        ),
        (
            Method::GET,
            "/api/v3/tag/detail/{id}",
            detail("v3/tag_detail"),
        ),
        (Method::GET, "/api/v3/system/backup", Json(one("v3/backup"))),
        (Method::DELETE, "/api/v3/system/backup/{id}", Nothing),
        (
            Method::POST,
            "/api/v3/system/backup/restore/{id}",
            Json(json!({})),
        ),
        (Method::GET, "/api/v3/update", Json(one("v3/update"))),
        (Method::GET, "/api/v3/language", Json(all("v3/languages"))),
        (
            Method::GET,
            "/api/v3/indexerflag",
            Json(all("v3/indexer_flags")),
        ),
        (Method::GET, "/api/v3/wanted/missing", paged("v3/episode")),
        (Method::GET, "/api/v3/wanted/cutoff", paged("v3/episode")),
        (Method::GET, "/api/v3/queue", pages("v3/queue_page")),
        (
            Method::GET,
            "/api/v3/queue/status",
            detail("v3/queue_status"),
        ),
        (Method::POST, "/api/v3/queue/grab/{id}", Nothing),
        (Method::POST, "/api/v3/queue/grab/bulk", Nothing),
        (Method::DELETE, "/api/v3/queue/{id}", Nothing),
        (Method::DELETE, "/api/v3/queue/bulk", Nothing),
        (Method::GET, "/api/v3/history", pages("v3/history_page")),
        (
            Method::GET,
            "/api/v3/history/series",
            Json(one("v3/history_record")),
        ),
        (Method::POST, "/api/v3/history/failed/{id}", Nothing),
        (Method::GET, "/api/v3/blocklist", pages("v3/blocklist_page")),
        (Method::DELETE, "/api/v3/blocklist/{id}", Nothing),
        (Method::DELETE, "/api/v3/blocklist/bulk", Nothing),
        (
            Method::GET,
            "/api/v3/command",
            Json(one("v3/command_rss_sync")),
        ),
        (
            Method::GET,
            "/api/v3/command/{id}",
            detail("v3/command_rss_sync"),
        ),
        (Method::DELETE, "/api/v3/command/{id}", Nothing),
        (Method::POST, "/api/v3/command", whole("v3/command_queued")),
        (Method::GET, "/api/v3/release", Json(one("v3/release"))),
        (Method::POST, "/api/v3/release", whole("v3/release_grab")),
        (Method::GET, "/api/v3/parse", detail("v3/parse")),
        (
            Method::GET,
            "/api/v3/manualimport",
            Json(one("v3/manual_import_candidate")),
        ),
        (
            Method::POST,
            "/api/v3/manualimport",
            Json(one("v3/manual_import_reprocessed")),
        ),
        (
            Method::GET,
            "/api/v3/importlistexclusion/paged",
            pages("v3/import_list_exclusion_page"),
        ),
        (
            Method::GET,
            "/api/v3/importlistexclusion/{id}",
            detail("v3/import_list_exclusion"),
        ),
        (
            Method::POST,
            "/api/v3/importlistexclusion",
            whole("v3/import_list_exclusion"),
        ),
        (
            Method::PUT,
            "/api/v3/importlistexclusion/{id}",
            whole("v3/import_list_exclusion"),
        ),
        (Method::DELETE, "/api/v3/importlistexclusion/{id}", Nothing),
        (Method::DELETE, "/api/v3/importlistexclusion/bulk", Nothing),
        (
            Method::GET,
            "/api/v3/customformat",
            Json(one("v3/custom_format")),
        ),
        (
            Method::GET,
            "/api/v3/customformat/{id}",
            detail("v3/custom_format"),
        ),
        (Method::GET, "/api/v3/customformat/schema", Json(json!([]))),
        (
            Method::POST,
            "/api/v3/customformat",
            whole("v3/custom_format"),
        ),
        (
            Method::PUT,
            "/api/v3/customformat/{id}",
            whole("v3/custom_format"),
        ),
        (Method::DELETE, "/api/v3/customformat/{id}", Nothing),
        (
            Method::PUT,
            "/api/v3/customformat/bulk",
            Json(one("v3/custom_format")),
        ),
        (Method::DELETE, "/api/v3/customformat/bulk", Nothing),
        (
            Method::GET,
            "/api/v3/autotagging",
            Json(one("v3/auto_tagging")),
        ),
        (
            Method::GET,
            "/api/v3/autotagging/{id}",
            detail("v3/auto_tagging"),
        ),
        (Method::GET, "/api/v3/autotagging/schema", Json(json!([]))),
        (
            Method::POST,
            "/api/v3/autotagging",
            whole("v3/auto_tagging"),
        ),
        (
            Method::PUT,
            "/api/v3/autotagging/{id}",
            whole("v3/auto_tagging"),
        ),
        (Method::DELETE, "/api/v3/autotagging/{id}", Nothing),
        (
            Method::GET,
            "/api/v3/remotepathmapping",
            Json(one("v3/remote_path_mapping")),
        ),
        (
            Method::GET,
            "/api/v3/remotepathmapping/{id}",
            detail("v3/remote_path_mapping"),
        ),
        (
            Method::POST,
            "/api/v3/remotepathmapping",
            whole("v3/remote_path_mapping"),
        ),
        (
            Method::PUT,
            "/api/v3/remotepathmapping/{id}",
            whole("v3/remote_path_mapping"),
        ),
        (Method::DELETE, "/api/v3/remotepathmapping/{id}", Nothing),
        (
            Method::GET,
            "/api/v3/config/naming",
            detail("v3/naming_config"),
        ),
        (
            Method::PUT,
            "/api/v3/config/naming/{id}",
            whole("v3/naming_config"),
        ),
        (
            Method::GET,
            "/api/v3/config/naming/examples",
            detail("v3/naming_examples"),
        ),
        (
            Method::GET,
            "/api/v3/config/mediamanagement",
            detail("v3/media_management_config"),
        ),
        (
            Method::PUT,
            "/api/v3/config/mediamanagement/{id}",
            whole("v3/media_management_config"),
        ),
        (
            Method::GET,
            "/api/v3/config/indexer",
            detail("v3/indexer_config"),
        ),
        (
            Method::PUT,
            "/api/v3/config/indexer/{id}",
            whole("v3/indexer_config"),
        ),
        (
            Method::GET,
            "/api/v3/config/downloadclient",
            detail("v3/download_client_config"),
        ),
        (
            Method::PUT,
            "/api/v3/config/downloadclient/{id}",
            whole("v3/download_client_config"),
        ),
        (
            Method::GET,
            "/api/v3/config/importlist",
            detail("v3/import_list_config"),
        ),
        (
            Method::PUT,
            "/api/v3/config/importlist/{id}",
            whole("v3/import_list_config"),
        ),
        (
            Method::GET,
            "/api/v3/delayprofile",
            Json(one("v3/delay_profile")),
        ),
        (
            Method::GET,
            "/api/v3/delayprofile/{id}",
            detail("v3/delay_profile"),
        ),
        (
            Method::POST,
            "/api/v3/delayprofile",
            whole("v3/delay_profile"),
        ),
        (
            Method::PUT,
            "/api/v3/delayprofile/{id}",
            whole("v3/delay_profile"),
        ),
        (Method::DELETE, "/api/v3/delayprofile/{id}", Nothing),
        (
            Method::PUT,
            "/api/v3/delayprofile/reorder/{id}",
            Json(one("v3/delay_profile")),
        ),
        (
            Method::GET,
            "/api/v3/releaseprofile",
            Json(one("v3/release_profile")),
        ),
        (
            Method::GET,
            "/api/v3/releaseprofile/{id}",
            detail("v3/release_profile"),
        ),
        (
            Method::POST,
            "/api/v3/releaseprofile",
            whole("v3/release_profile"),
        ),
        (
            Method::PUT,
            "/api/v3/releaseprofile/{id}",
            whole("v3/release_profile"),
        ),
        (Method::DELETE, "/api/v3/releaseprofile/{id}", Nothing),
        (
            Method::GET,
            "/api/v3/qualitydefinition",
            Json(all("v3/quality_definitions")),
        ),
        (
            Method::GET,
            "/api/v3/qualitydefinition/{id}",
            Json(input("quality_definition")),
        ),
        (
            Method::PUT,
            "/api/v3/qualitydefinition/{id}",
            Json(input("quality_definition")),
        ),
        (
            Method::PUT,
            "/api/v3/qualitydefinition/update",
            Json(all("v3/quality_definitions")),
        ),
        (
            Method::GET,
            "/api/v3/qualitydefinition/limits",
            detail("v3/quality_definition_limits"),
        ),
        (
            Method::GET,
            "/api/v5/history/season",
            Json(one("v5/history_record")),
        ),
        (
            Method::GET,
            "/api/v5/history/episode",
            Json(one("v5/history_record")),
        ),
        (
            Method::GET,
            "/api/v5/statistics",
            match library {
                // Sonarr always lists the breakdowns, empty for an empty library.
                Library::Empty => Json(json!({
                    "qualityProfileStatistics": [],
                    "qualityStatistics": [],
                    "tagStatistics": [],
                })),
                Populated => Json(named("v5/statistics")),
            },
        ),
        (
            Method::PUT,
            "/api/v5/series/{id}/season",
            whole("v5/season"),
        ),
        (
            Method::GET,
            "/api/v5/release",
            Json(one("v5/release_decision")),
        ),
    ];
    if let Some(kind) = provider(path) {
        answers.extend([
            (Method::GET, "/api/v3/{kind}", Json(one(kind))),
            (Method::GET, "/api/v3/{kind}/{id}", detail(kind)),
            (Method::GET, "/api/v3/{kind}/schema", Json(one(kind))),
            (Method::POST, "/api/v3/{kind}", whole(kind)),
            (Method::PUT, "/api/v3/{kind}/{id}", whole(kind)),
            (Method::PUT, "/api/v3/{kind}/bulk", Json(one(kind))),
            (Method::DELETE, "/api/v3/{kind}/{id}", Nothing),
            (Method::DELETE, "/api/v3/{kind}/bulk", Nothing),
            (
                Method::POST,
                "/api/v3/{kind}/test",
                match library {
                    Library::Empty => Nothing,
                    Populated => Failures(json!([{
                        "propertyName": "host",
                        "errorMessage": "Connection refused, retry later",
                        "severity": "error",
                        "isWarning": false
                    }])),
                },
            ),
            (
                Method::POST,
                "/api/v3/{kind}/testall",
                Json(all("v3/provider_test_all_mixed")),
            ),
        ]);
    }
    answers
}

/// What one run wrote and returned, with an end marker after each stream
/// so a change to a trailing newline shows.
fn run(row: &Row, format: &str, library: Library) -> String {
    let (argv, code, out, err) = execute(row, format, library);
    format!(
        "$ {}\nexit {code}\n--- stdout\n{out}␄\n--- stderr\n{err}␄\n",
        argv.join(" ")
    )
}

/// Runs `row` and returns its command line, exit status, stdout and stderr.
fn execute<'r>(
    row: &'r Row,
    format: &'r str,
    library: Library,
) -> (Vec<&'r str>, String, String, String) {
    let memory = memory();
    for (method, route, body) in answers(row.path, library) {
        memory.respond_with(method, route, body.canned());
    }
    let mut argv = vec!["sonarr", "--yes", "--output", format];
    argv.extend(row.path.split(' '));
    argv.extend(row.args);
    let stdin = row.stdin.map_or_default(|name| input(name).to_string());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = sonarr_cli::run_with_client(
        &argv,
        &MapEnv::new().with("TZ", "UTC").with("NO_COLOR", "1"),
        client_for(&memory),
        Stdio {
            out: &mut out,
            err: &mut err,
            stdin: &mut Stdin::piped(&stdin),
        },
    );
    if matches!(row.path, "series list" | "tags list") {
        let requests = memory.requests();
        assert_eq!(requests.len(), 1, "{}", row.path);
        for request in requests {
            assert!(
                !request
                    .query
                    .iter()
                    .any(|(key, _)| matches!(key.as_str(), "page" | "pageSize")),
                "{} sent paging parameters: {:?}",
                row.path,
                request.query
            );
        }
    }
    let out = String::from_utf8_lossy(&out).into_owned();
    let err = String::from_utf8_lossy(&err).into_owned();
    if format != "csv" {
        assert!(!out.contains('\r'), "{} as {format}: {out:?}", row.path);
    }
    let code = (0..=u8::MAX)
        .find(|number| ExitCode::from(*number) == code)
        .map_or_else(|| format!("{code:?}"), |number| number.to_string());
    (argv, code, out, err)
}

/// The records of RFC 4180 `text`: quoted fields may hold separators, quotes
/// and line breaks.
fn csv_records(text: &str) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut record = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match (quoted, ch) {
            (true, '"') if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            (_, '"') => quoted = !quoted,
            (false, ',') => record.push(std::mem::take(&mut field)),
            (false, '\n') => {
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
            (_, other) => field.push(other),
        }
    }
    assert!(!quoted && field.is_empty(), "unterminated CSV: {text:?}");
    records
}

/// Raw log text, printed as Sonarr sent it in every format but JSON.
const RAW_TEXT: &[&str] = &["logs file"];

#[test]
fn csv_is_one_header_and_records_of_its_width_with_no_json_in_a_cell() {
    for row in ROWS.iter().filter(|row| !RAW_TEXT.contains(&row.path)) {
        for library in [Library::Empty, Library::Populated] {
            let (_, code, out, err) = execute(row, "csv", library);
            if code != "0" && code != "3" && code != "4" {
                continue;
            }
            let records = csv_records(&out);
            let Some((header, body)) = records.split_first() else {
                continue;
            };
            for record in body {
                assert_eq!(
                    record.len(),
                    header.len(),
                    "{}: a record is not as wide as the header {header:?}:\n{out}{err}",
                    row.path
                );
            }
            for cell in records.iter().flatten() {
                let json = serde_json::from_str::<Value>(cell);
                assert!(
                    !matches!(json, Ok(Value::Array(_) | Value::Object(_))),
                    "{}: JSON in a cell {cell:?}:\n{out}",
                    row.path
                );
            }
        }
    }
}

/// Every format of `row`, from an empty Sonarr and a populated one. An
/// empty run that prints the same as the populated one is not repeated.
fn render(row: &Row) -> String {
    let mut sections = Vec::new();
    for format in ["table", "csv", "json"] {
        let populated = run(row, format, Library::Populated);
        let empty = run(row, format, Library::Empty);
        sections.push(format!("=== {format}, populated\n{populated}\n"));
        if empty == populated {
            sections.push(format!("=== {format}, empty: as populated\n\n"));
        } else {
            sections.push(format!("=== {format}, empty\n{empty}\n"));
        }
    }
    sections.concat()
}

/// The full CLI path of every operation the catalogue gives a command, and
/// whether its policy is destructive.
fn catalogued_paths() -> BTreeMap<String, bool> {
    struct Paths(BTreeMap<String, bool>);
    impl Visitor for Paths {
        fn operation<O: Operation>(&mut self) {
            if let Some(cli) = O::SPEC.adapters.cli {
                self.0.insert(cli.path(), O::SPEC.policy.is_destructive());
            }
        }
    }
    let mut paths = Paths(BTreeMap::new());
    visit(&mut paths);
    paths.0
}

#[test]
fn every_catalogued_command_has_one_row() {
    let rows: Vec<String> = ROWS.iter().map(|row| row.path.to_owned()).collect();
    let unique: BTreeSet<String> = rows.iter().cloned().collect();
    assert_eq!(rows.len(), unique.len(), "a command has two rows");
    assert_eq!(unique, catalogued_paths().into_keys().collect());
}

#[test]
fn exactly_the_destructive_commands_are_refused_without_yes() {
    let destructive = catalogued_paths();
    for row in ROWS {
        let memory = memory();
        for (method, route, body) in answers(row.path, Library::Populated) {
            memory.respond_with(method, route, body.canned());
        }
        let mut argv = vec!["sonarr"];
        argv.extend(row.path.split(' '));
        argv.extend(row.args);
        let stdin = row.stdin.map_or_default(|name| input(name).to_string());
        let run = common_run(&memory, &argv, &mut Stdin::piped(&stdin));
        let asks = destructive.get(row.path) == Some(&true);
        assert_eq!(
            run.err.contains("pass --yes"),
            asks,
            "{argv:?}: {}",
            run.err
        );
        assert_eq!(memory.requests().is_empty(), asks, "{argv:?}");
        if asks {
            assert_eq!(run.code, ExitCode::from(2), "{argv:?}");
            assert_eq!(run.out, "", "{argv:?}");
        }
    }
}

/// `value` with a terminal control sequence at the end of every string that is
/// free text rather than a date.
fn with_control_sequences(value: Value) -> Value {
    match value {
        Value::String(text) if !text.starts_with(|first: char| first.is_ascii_digit()) => {
            Value::String(format!("{text}\u{1b}]0;x\u{7}"))
        }
        Value::Array(items) => items.into_iter().map(with_control_sequences).collect(),
        Value::Object(fields) => fields
            .into_iter()
            .map(|(key, field)| (key, with_control_sequences(field)))
            .collect(),
        other @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_)) => other,
    }
}

#[test]
fn no_table_or_card_passes_on_a_control_character() {
    let mut escaped = 0_usize;
    for row in ROWS.iter().filter(|row| !RAW_TEXT.contains(&row.path)) {
        let memory = InMemory::new();
        for (method, route, body) in answers(row.path, Library::Populated) {
            let body = match body {
                Body::Json(body) => Body::Json(with_control_sequences(body)),
                Body::Failures(body) => Body::Failures(with_control_sequences(body)),
                other @ (Body::Nothing | Body::Text(_) | Body::Root) => other,
            };
            memory.respond_with(method, route, body.canned());
        }
        let mut argv = vec!["sonarr", "--yes", "--output", "table"];
        argv.extend(row.path.split(' '));
        argv.extend(row.args);
        let stdin = row.stdin.map_or_default(|name| input(name).to_string());
        let run = common_run(&memory, &argv, &mut Stdin::piped(&stdin));
        for text in [&run.out, &run.err] {
            assert!(
                !text.contains(|ch: char| ch.is_control() && ch != '\n'),
                "{argv:?}: {text:?}"
            );
        }
        escaped = escaped.saturating_add(usize::from(run.out.contains(r"\u{1b}]0;x\u{7}")));
    }
    assert!(escaped > 60, "only {escaped} commands showed the sequence");
}

#[test]
fn every_command_renders_in_every_format() {
    for row in ROWS {
        let snapshot = match row.path.strip_prefix("manual-import ") {
            Some(action) => format!("import_manual_{action}"),
            None => row.path.replace([' ', '-'], "_"),
        };
        insta::assert_snapshot!(snapshot, render(row));
    }
}
