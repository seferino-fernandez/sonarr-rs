//! Write failures and closed pipes on standard output, and the help text and
//! accepted values of every enum-valued flag.

use std::io::{self, Write};
use std::process::ExitCode;

use predicates::str::contains;
use serde_json::json;
use sonarr_core::Method;
use sonarr_core::testing::InMemory;

use crate::common::memory;
use crate::common::{Failing, sent, sonarr};

/// An in-memory Sonarr answering `GET /api/v3/tag` with `count` tags.
fn with_tags(count: usize) -> InMemory {
    let tags: Vec<serde_json::Value> = (1..=count)
        .map(|id| json!({"id": id, "label": format!("tag-label-{id:05}")}))
        .collect();
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/tag", 200, tags);
    memory
}

/// Runs `args` against `memory` with standard output on a full device and
/// asserts the write error was reported as one `sonarr:` line on standard
/// error with exit code 1, not a panic.
fn assert_full_device_reported(memory: &InMemory, args: &[&str]) {
    let mut err = Vec::new();
    let code = sonarr()
        .against(memory)
        .args(args)
        .run_into(&mut Failing(io::ErrorKind::StorageFull), &mut err);
    let stderr = String::from_utf8_lossy(&err);
    assert_eq!(code, ExitCode::FAILURE, "{args:?}: stderr {stderr:?}");
    assert!(stderr.starts_with("sonarr:"), "{args:?}: stderr {stderr:?}");
    assert_eq!(stderr.lines().count(), 1, "{args:?}: stderr {stderr:?}");
    assert!(!stderr.contains("panicked"), "{args:?}: stderr {stderr:?}");
}

/// Standard output read by a consumer that closes it after the first line,
/// like `| head -1`.
#[derive(Default)]
struct ClosedAfterFirstLine(Vec<u8>);

impl Write for ClosedAfterFirstLine {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.0.contains(&b'\n') {
            return Err(io::Error::from(io::ErrorKind::BrokenPipe));
        }
        let line = bytes
            .split_inclusive(|&byte| byte == b'\n')
            .next()
            .unwrap_or_default();
        self.0.extend_from_slice(line);
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.0.contains(&b'\n') {
            return Err(io::Error::from(io::ErrorKind::BrokenPipe));
        }
        Ok(())
    }
}

impl sonarr_cli::Output for ClosedAfterFirstLine {}

#[test]
fn tags_list_on_a_full_device_exits_1_in_every_format() {
    let memory = with_tags(2);

    for format in ["table", "csv", "json"] {
        assert_full_device_reported(&memory, &["--output", format, "tags", "list"]);
    }
    assert_eq!(sent(&memory), ["GET /api/v3/tag"; 3]);
}

#[test]
fn config_naming_get_csv_on_a_full_device_exits_1() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/config/naming",
        200,
        json!({"id": 1, "renameEpisodes": true}),
    );

    assert_full_device_reported(&memory, &["--output", "csv", "settings", "get", "naming"]);
    assert_eq!(sent(&memory), ["GET /api/v3/config/naming"]);
}

#[test]
fn indexers_get_csv_on_a_full_device_exits_1() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/{kind}/{id}",
        200,
        json!({
            "id": 3,
            "name": "Indexer",
            "implementation": "Newznab",
            "fields": []
        }),
    );

    assert_full_device_reported(&memory, &["--output", "csv", "indexers", "get", "3"]);
    assert_eq!(sent(&memory), ["GET /api/v3/indexer/3"]);
}

#[test]
fn tags_list_into_a_closed_pipe_exits_0_silently() {
    let memory = with_tags(5000);
    let mut out = ClosedAfterFirstLine::default();
    let mut err = Vec::new();

    let code = sonarr()
        .against(&memory)
        .args(["tags", "list"])
        .run_into(&mut out, &mut err);

    let stderr = String::from_utf8_lossy(&err);
    assert!(!out.0.is_empty(), "expected a first line of output");
    assert_eq!(code, ExitCode::SUCCESS, "stderr {stderr:?}");
    assert!(stderr.is_empty(), "stderr {stderr:?}");
    assert_eq!(sent(&memory), ["GET /api/v3/tag"]);
}

/// Completions treat an early-closing reader as a silent success too.
#[test]
fn completions_bash_into_a_closed_pipe_exits_0_silently() {
    let mut out = ClosedAfterFirstLine::default();
    let mut err = Vec::new();

    let code = sonarr()
        .args(["completions", "bash"])
        .run_into(&mut out, &mut err);

    let stderr = String::from_utf8_lossy(&err);
    assert!(!out.0.is_empty(), "expected a first line of output");
    assert_eq!(code, ExitCode::SUCCESS, "stderr {stderr:?}");
    assert!(stderr.is_empty(), "stderr {stderr:?}");
}

// Every enum-valued flag and its accepted values, as `--help` lists them.
const INPUT_ENUM_BASELINE: &[(&[&str], &str, &[&str])] = &[
    (&["queue", "list"], "sort-direction", &["asc", "desc"]),
    (
        &["queue", "list"],
        "status",
        &[
            "unknown",
            "queued",
            "paused",
            "downloading",
            "completed",
            "failed",
            "warning",
            "delay",
            "download-client-unavailable",
            "fallback",
        ],
    ),
    (
        &["queue", "list"],
        "protocol",
        &["unknown", "usenet", "torrent"],
    ),
    (&["blocklist", "list"], "sort-direction", &["asc", "desc"]),
    (
        &["blocklist", "list"],
        "protocol",
        &["unknown", "usenet", "torrent"],
    ),
    (&["history", "list"], "sort-direction", &["asc", "desc"]),
    (
        &["history", "list"],
        "event-type",
        &[
            "unknown",
            "grabbed",
            "series-folder-imported",
            "download-folder-imported",
            "download-failed",
            "episode-file-deleted",
            "episode-file-renamed",
            "download-ignored",
        ],
    ),
    (
        &["history", "series"],
        "event-type",
        &[
            "unknown",
            "grabbed",
            "series-folder-imported",
            "download-folder-imported",
            "download-failed",
            "episode-file-deleted",
            "episode-file-renamed",
            "download-ignored",
        ],
    ),
    (&["logs", "list"], "sort-direction", &["asc", "desc"]),
    (
        &["logs", "list"],
        "level",
        &["trace", "debug", "info", "warn", "error", "fatal"],
    ),
    (
        &["manual-import", "commit"],
        "import-mode",
        &["move", "copy", "auto"],
    ),
    (
        &["series", "bulk-edit"],
        "monitor-new-items",
        &["all", "none"],
    ),
    (
        &["series", "bulk-edit"],
        "series-type",
        &["standard", "daily", "anime"],
    ),
    (
        &["series", "bulk-edit"],
        "apply-tags",
        &["add", "remove", "replace"],
    ),
    (
        &["download-clients", "bulk-edit"],
        "apply-tags",
        &["add", "remove", "replace"],
    ),
    (
        &["indexers", "bulk-edit"],
        "apply-tags",
        &["add", "remove", "replace"],
    ),
    (
        &["import-lists", "bulk-edit"],
        "apply-tags",
        &["add", "remove", "replace"],
    ),
    (&["exclusions", "list"], "sort-direction", &["asc", "desc"]),
    (&["wanted", "missing"], "sort-direction", &["asc", "desc"]),
    (&["wanted", "cutoff"], "sort-direction", &["asc", "desc"]),
];

#[test]
fn core_enum_help_matches_captured_values() {
    for &(command, flag, before) in INPUT_ENUM_BASELINE {
        let help = sonarr()
            .args(command)
            .arg("--help")
            .assert()
            .success()
            .get_output()
            .out
            .clone();
        let marker = format!("--{flag} ");
        let mut values: Vec<_> = help
            .lines()
            .skip_while(|line| !line.trim_start().starts_with(&marker))
            .skip(1)
            .take_while(|line| {
                !line.trim_start().starts_with("--") && !line.trim_start().starts_with("-h,")
            })
            .filter_map(|line| {
                line.trim_start()
                    .strip_prefix("- ")?
                    .split_once(':')
                    .map(|(value, _)| value)
            })
            .collect();
        let mut expected = if flag == "sort-direction" {
            vec!["ascending", "descending"]
        } else {
            before.to_vec()
        };
        values.sort_unstable();
        expected.sort_unstable();
        assert_eq!(values, expected, "{command:?} --{flag}: {help}");
        if flag == "sort-direction" {
            assert!(
                help.contains("alias: asc") && help.contains("alias: desc"),
                "{help}"
            );
        }
    }
}

#[test]
fn core_enum_flags_reject_unknown_values() {
    for &(command, flag, _) in INPUT_ENUM_BASELINE {
        for value in ["Other", "someFutureValue", "default"] {
            sonarr()
                .args(command)
                .arg(format!("--{flag}"))
                .arg(value)
                .assert()
                .code(2)
                .stderr(contains(format!("invalid value '{value}'")));
        }
    }
}

#[test]
fn core_enum_sort_aliases_are_accepted() {
    for &(command, flag, _) in INPUT_ENUM_BASELINE {
        if flag != "sort-direction" {
            continue;
        }
        for value in ["asc", "desc", "ascending", "descending"] {
            // Valid parsing reaches the isolated missing-API-key configuration.
            sonarr()
                .args(command)
                .args(["--sort-direction", value])
                .assert()
                .code(1)
                .stderr(contains("no API key configured"));
        }
    }
}
