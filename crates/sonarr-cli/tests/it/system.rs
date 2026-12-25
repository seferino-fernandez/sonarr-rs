//! The system, tasks, status and API info, backups, tags and root folders
//! commands, and the top-level and logs help and usage errors.

use std::process::ExitCode;

use predicates::prelude::PredicateBooleanExt;
use predicates::str::{contains, diff, is_match};
use serde_json::json;
use sonarr_core::Method;
use sonarr_core::testing::{Canned, InMemory, RecordedBody};

use crate::common::{fixture, memory};
use crate::common::{json_body, only_request, run_against, sent, sonarr};

#[test]
fn calendar_invalid_dates_fail_before_configuration_access() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    for args in [
        vec!["calendar", "list", "--start", "bad-date"],
        vec![
            "calendar",
            "list",
            "--start",
            "2026-06-24",
            "--end",
            "bad-date",
        ],
    ] {
        sonarr()
            .env("SONARR_CONFIG", &config)
            .env("XDG_CONFIG_HOME", dir.path())
            .env("HOME", dir.path())
            .args(args)
            .assert()
            .code(2)
            .stdout(diff(""))
            .stderr(diff(
                "sonarr: invalid date \"bad-date\": expected YYYY-MM-DD or an RFC 3339 timestamp\n",
            ));
    }
    assert!(!config.exists());
}

#[test]
fn backups_missing_archive_fails_before_configuration_access() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    let archive = dir.path().join("missing-backup.zip");
    assert!(!archive.exists());
    sonarr()
        .env("SONARR_CONFIG", &config)
        .env("XDG_CONFIG_HOME", dir.path())
        .env("HOME", dir.path())
        .args(["backups", "restore", "--file"])
        .arg(&archive)
        .assert()
        .code(1)
        .stdout(diff(""))
        .stderr(diff(format!(
            "sonarr: backup archive '{}': No such file or directory (os error 2)\n",
            archive.display()
        )));
    assert!(!config.exists());
}

#[test]
fn help_lists_subcommands() {
    sonarr().arg("--help").assert().success().stdout(
        contains("status")
            .and(contains("series"))
            .and(contains("logs")),
    );
}

#[test]
fn logs_help_lists_operations() {
    sonarr().args(["logs", "--help"]).assert().success().stdout(
        is_match(r"(?m)^\s+list\b")
            .unwrap()
            .and(is_match(r"(?m)^\s+files\b").unwrap())
            .and(is_match(r"(?m)^\s+file\b").unwrap()),
    );
}

#[test]
fn logs_reject_unknown_level_before_configuration_access() {
    sonarr()
        .args(["logs", "list", "--level", "bogus"])
        .assert()
        .code(2)
        .stderr(
            contains("invalid value 'bogus' for '--level <LEVEL>'")
                .and(contains("trace"))
                .and(contains("debug"))
                .and(contains("info"))
                .and(contains("warn"))
                .and(contains("error"))
                .and(contains("fatal"))
                .and(contains("no API key configured").not()),
        );
}

#[test]
fn logs_reject_negative_tail_at_argument_parsing() {
    sonarr()
        .args(["logs", "file", "--tail", "-1"])
        .assert()
        .code(2)
        .stderr(
            contains("unexpected argument '-1' found").and(contains("no API key configured").not()),
        );
}

#[test]
fn a_log_tail_without_a_final_newline_prints_as_sent() {
    let printed: Vec<String> = ["table", "csv", "json"]
        .into_iter()
        .map(|format| {
            let memory = memory();
            memory.respond_with(
                Method::GET,
                "/api/v3/log/file/{filename}",
                Canned::text(200, "first\nsecond"),
            );
            let run = sonarr()
                .args([
                    "--output",
                    format,
                    "logs",
                    "file",
                    "sonarr.txt",
                    "--tail",
                    "1",
                ])
                .against(&memory)
                .output();
            assert_eq!(run.code, ExitCode::SUCCESS, "{format}: {}", run.err);
            format!("=== {format}\n{}␄\n", run.out)
        })
        .collect();
    insta::assert_snapshot!(printed.concat());
}

#[test]
fn help_lists_system_task_subcommands() {
    sonarr()
        .args(["system", "--help"])
        .assert()
        .success()
        .stdout(
            is_match(r"(?m)^\s+status\b")
                .unwrap()
                .and(is_match(r"(?m)^\s+health\b").unwrap())
                .and(is_match(r"(?m)^\s+disk-space\b").unwrap()),
        );
    sonarr()
        .args(["tasks", "--help"])
        .assert()
        .success()
        .stdout(
            is_match(r"(?m)^\s+list\b")
                .unwrap()
                .and(is_match(r"(?m)^\s+get\b").unwrap()),
        );
}

#[test]
fn system_task_list_prints_table_from_sonarr() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/system/task",
        200,
        json!([{
            "id": 7,
            "name": "RSS Sync",
            "taskName": "RssSync",
            "interval": 15,
            "lastExecution": "2026-01-14T04:29:53Z",
            "nextExecution": "2026-01-14T04:44:53Z"
        }]),
    );
    sonarr()
        .against(&memory)
        .args(["tasks", "list"])
        .assert()
        .success()
        .stdout(
            is_match(r"(?m)^\|\s*ID\s*\|\s*Name\s*\|\s*Interval\s*\|\s*Last Execution\s*\|\s*Next Execution\s*\|$")
                .unwrap()
                .and(contains("RSS Sync")),
        );
    assert_eq!(sent(&memory), ["GET /api/v3/system/task"]);
}

#[test]
fn tag_delete_404_reports_not_found() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/tag/{id}", Canned::text(404, ""));
    sonarr()
        .against(&memory)
        .args(["tags", "delete", "5"])
        .assert()
        .failure()
        .stderr(contains("Tag 5 not found."));
    assert_eq!(sent(&memory), ["DELETE /api/v3/tag/5"]);
}

#[test]
fn tags_add_and_update_send_the_label_and_id() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/tag",
        201,
        json!({"id": 3, "label": "anime"}),
    );
    memory.respond(
        Method::PUT,
        "/api/v3/tag/{id}",
        202,
        json!({"id": 3, "label": "cartoon"}),
    );
    sonarr()
        .against(&memory)
        .args(["--output", "csv", "tags", "create", "anime"])
        .assert()
        .success()
        .stdout(diff("ID,Label\n3,anime\n"));
    sonarr()
        .against(&memory)
        .args([
            "--output", "csv", "tags", "update", "3", "--label", "cartoon",
        ])
        .assert()
        .success()
        .stdout(diff("ID,Label\n3,cartoon\n"));
    assert_eq!(sent(&memory), ["POST /api/v3/tag", "PUT /api/v3/tag/3"]);
    let requests = memory.requests();
    assert_eq!(json_body(&requests[0])["label"], "anime");
    let update = json_body(&requests[1]);
    assert_eq!(update["id"], 3);
    assert_eq!(update["label"], "cartoon");
}

#[test]
fn root_folders_add_sends_the_path() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/rootfolder",
        201,
        json!({"id": 4, "path": "/tv"}),
    );
    sonarr()
        .against(&memory)
        .args(["--output", "json", "root-folders", "create", "/tv"])
        .assert()
        .success()
        .stdout(contains("\"path\": \"/tv\""));
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/rootfolder");
    assert_eq!(json_body(&request)["path"], "/tv");
}

#[test]
fn system_task_get_404_reports_not_found() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/system/task/{id}",
        404,
        json!({"message": "not found"}),
    );
    sonarr()
        .against(&memory)
        .args(["tasks", "get", "999"])
        .assert()
        .failure()
        .stderr(contains("Task 999 not found: not found"));
    assert_eq!(sent(&memory), ["GET /api/v3/system/task/999"]);
}

#[test]
fn help_lists_system_api_info() {
    sonarr()
        .args(["system", "--help"])
        .assert()
        .success()
        .stdout(
            is_match(r"(?m)^\s+api-info\s+Show API info \(current/deprecated versions\)\.?$")
                .unwrap(),
        );
}

/// Queues a minimal status resource for `GET /api/v3/system/status`.
fn respond_system_status(memory: &InMemory) {
    memory.respond(
        Method::GET,
        "/api/v3/system/status",
        200,
        json!({
            "appName": "Sonarr",
            "instanceName": "Sonarr",
            "version": "5.0.0.3001",
            "osName": "ubuntu",
            "runtimeVersion": "8.0.11"
        }),
    );
}

/// Queues `GET /api` answering `status` with `body`.
fn respond_api_root(memory: &InMemory, status: u16, body: &serde_json::Value) {
    memory.respond_with(
        Method::GET,
        "/api",
        Canned::json(status, body).header("X-Application-Version", "5.0.0.3001"),
    );
}

const V3_NOTICE: &str =
    "Server prefers API v5; v3, which sonarr-rs uses, is deprecated on this server.";

#[test]
fn status_table_shows_the_current_api_and_notice_for_a_v5_preferring_server() {
    let memory = memory();
    respond_system_status(&memory);
    respond_api_root(&memory, 200, &fixture("v3", "api_info_v5_current"));

    for args in [&["status"][..], &["system", "status"][..]] {
        sonarr()
            .against(&memory)
            .args(args)
            .assert()
            .success()
            .stdout(
                is_match(r"(?m)^\s+API Version\s+v5$")
                    .unwrap()
                    .and(contains(V3_NOTICE)),
            );
    }
    assert_eq!(
        sent(&memory),
        [
            "GET /api/v3/system/status",
            "GET /api",
            "GET /api/v3/system/status",
            "GET /api",
        ]
    );
}

#[test]
fn status_table_shows_no_notice_for_a_v3_current_server() {
    let memory = memory();
    respond_system_status(&memory);
    respond_api_root(&memory, 200, &fixture("v3", "api_info_v3_current"));

    sonarr()
        .against(&memory)
        .arg("status")
        .assert()
        .success()
        .stdout(
            is_match(r"(?m)^\s+API Version\s+v3$")
                .unwrap()
                .and(contains("deprecated").not()),
        );
    assert_eq!(sent(&memory), ["GET /api/v3/system/status", "GET /api"]);
}

#[test]
fn status_table_still_succeeds_when_detection_fails() {
    let memory = memory();
    respond_system_status(&memory);
    respond_api_root(&memory, 401, &json!({"message": "Unauthorized"}));

    sonarr()
        .against(&memory)
        .arg("status")
        .assert()
        .success()
        .stdout(
            contains("Sonarr")
                .and(contains("API Version").not())
                .and(contains("deprecated").not()),
        );
    assert_eq!(sent(&memory), ["GET /api/v3/system/status", "GET /api"]);
}

#[test]
fn status_json_and_csv_do_not_request_api_info() {
    let memory = memory();
    respond_system_status(&memory);
    respond_api_root(&memory, 200, &fixture("v3", "api_info_v5_current"));

    sonarr()
        .against(&memory)
        .args(["--output", "json", "status"])
        .assert()
        .success()
        .stdout(contains("\"version\": \"5.0.0.3001\"").and(contains("apiInfo").not()));
    sonarr()
        .against(&memory)
        .args(["--output", "csv", "status"])
        .assert()
        .success()
        .stdout(
            contains("App,Instance,Version,OS,Runtime\n")
                .and(contains("Sonarr,Sonarr,5.0.0.3001,ubuntu,8.0.11\n")),
        );
    assert_eq!(
        sent(&memory),
        ["GET /api/v3/system/status", "GET /api/v3/system/status"]
    );
}

#[test]
fn system_api_info_prints_table_json_and_csv() {
    let memory = memory();
    respond_api_root(&memory, 200, &fixture("v3", "api_info_v5_current"));

    sonarr()
        .against(&memory)
        .args(["system", "api-info"])
        .assert()
        .success()
        .stdout(
            is_match(r"(?m)^\|\s*Current\s*\|\s*Deprecated\s*\|$")
                .unwrap()
                .and(is_match(r"(?m)^\|\s*v5\s*\|\s*v3\s*\|$").unwrap()),
        );
    sonarr()
        .against(&memory)
        .args(["--output", "json", "system", "api-info"])
        .assert()
        .success()
        .stdout(contains("\"current\": \"v5\"").and(contains("\"deprecated\": [")));
    sonarr()
        .against(&memory)
        .args(["--output", "csv", "system", "api-info"])
        .assert()
        .success()
        .stdout(contains("Current,Deprecated\nv5,v3\n"));
    assert_eq!(sent(&memory), ["GET /api", "GET /api", "GET /api"]);
}

#[test]
fn help_lists_system_restart_and_shutdown() {
    sonarr()
        .args(["system", "--help"])
        .assert()
        .success()
        .stdout(
            is_match(r"(?m)^\s+restart\b")
                .unwrap()
                .and(is_match(r"(?m)^\s+shutdown\b").unwrap()),
        );
}

#[test]
fn backups_restore_needs_exactly_one_of_id_and_file_before_configuration_access() {
    for (args, clap_error) in [
        (
            &["backups", "restore"][..],
            "the following required arguments were not provided",
        ),
        (
            &["backups", "restore", "7", "--file", "backup.zip"][..],
            "the argument '[ID]' cannot be used with '--file <PATH>'",
        ),
    ] {
        sonarr().args(args).assert().failure().code(2).stderr(
            contains(clap_error)
                .and(contains("--file"))
                .and(contains("no API key configured").not()),
        );
    }
}

#[test]
fn backups_zero_ids_are_rejected_before_configuration_access() {
    for (args, clap_error) in [
        (
            &["backups", "restore", "0"][..],
            "invalid value '0' for '[ID]'",
        ),
        (
            &["backups", "delete", "0"][..],
            "invalid value '0' for '<ID>'",
        ),
    ] {
        sonarr().args(args).assert().failure().code(2).stderr(
            contains(clap_error)
                .and(contains("0"))
                .and(contains("no API key configured").not()),
        );
    }
}

#[test]
fn backups_list_prints_the_backups_and_bare_backups_is_a_usage_error() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/system/backup",
        200,
        json!([{
            "id": 7,
            "name": "sonarr_backup_v4.0.0_2026.10.20.zip",
            "path": "/backup/scheduled/sonarr_backup_v4.0.0_2026.10.20.zip",
            "type": "scheduled",
            "size": 540,
            "time": "2026-10-20T04:29:53Z"
        }]),
    );

    let list = run_against(&memory, &["--output", "csv", "backups", "list"]);
    assert_eq!(
        list,
        "ID,Name,Path,Size,Time\n\
         7,sonarr_backup_v4.0.0_2026.10.20.zip,/backup/scheduled/sonarr_backup_v4.0.0_2026.10.20.zip,540,2026-10-20T04:29:53Z\n"
    );
    sonarr()
        .against(&memory)
        .args(["--output", "csv", "backups"])
        .assert()
        .code(2)
        .stdout(diff(""));
    assert_eq!(sent(&memory), ["GET /api/v3/system/backup"]);
}

#[test]
fn backups_delete_prints_the_receipt() {
    let memory = memory();
    memory.respond(Method::DELETE, "/api/v3/system/backup/{id}", 200, json!({}));

    let json = run_against(&memory, &["--output", "json", "backups", "delete", "7"]);
    let receipt: serde_json::Value = serde_json::from_str(&json).expect("receipt is JSON");
    assert_eq!(
        receipt,
        json!({"operation": "delete", "backupIds": [7], "count": 1, "queued": false})
    );
    let csv = run_against(&memory, &["--output", "csv", "backups", "delete", "7"]);
    assert_eq!(csv, "Operation,Backup ID,Count,Queued\ndelete,7,1,false\n");
    assert_eq!(
        sent(&memory),
        [
            "DELETE /api/v3/system/backup/7",
            "DELETE /api/v3/system/backup/7"
        ]
    );
}

/// Queues `{"restartRequired": true}` for `POST route`.
fn respond_restore(memory: &InMemory, route: &str) {
    memory.respond(Method::POST, route, 200, json!({"restartRequired": true}));
}

#[test]
fn backups_restore_by_id_prints_the_flag_and_hints_restart_on_stderr() {
    let memory = memory();
    respond_restore(&memory, "/api/v3/system/backup/restore/{id}");

    sonarr()
        .against(&memory)
        .args(["--output", "table", "backups", "restore", "7"])
        .assert()
        .success()
        .stdout(
            is_match(r"(?m)^\|\s*Restart Required\s*\|$")
                .unwrap()
                .and(is_match(r"(?m)^\|\s*Yes\s*\|$").unwrap())
                .and(contains("sonarr system restart").not()),
        )
        .stderr(contains("sonarr system restart"));
    assert_eq!(sent(&memory), ["POST /api/v3/system/backup/restore/7"]);
}

/// The restore flush must put the buffered table before the stderr restart hint.
#[test]
fn backups_restore_by_id_prints_the_table_before_the_restart_hint() {
    let memory = memory();
    respond_restore(&memory, "/api/v3/system/backup/restore/{id}");

    let (code, combined) = sonarr()
        .against(&memory)
        .args(["--output", "table", "backups", "restore", "7"])
        .combined();
    assert_eq!(code, ExitCode::SUCCESS, "output {combined:?}");
    let table = combined
        .find("Restart Required")
        .expect("table text in combined output");
    let hint = combined
        .find("Sonarr loads the restored backup on its next restart; run `sonarr system restart`.")
        .expect("hint text in combined output");
    assert!(
        table < hint,
        "table must precede stderr hint: output {combined:?}"
    );
    assert_eq!(sent(&memory), ["POST /api/v3/system/backup/restore/7"]);
}

#[test]
fn backups_restore_by_id_json_is_sonarrs_object() {
    let memory = memory();
    respond_restore(&memory, "/api/v3/system/backup/restore/{id}");

    let stdout = run_against(&memory, &["--output", "json", "backups", "restore", "7"]);
    let body: serde_json::Value = serde_json::from_str(&stdout).expect("stdout is only JSON");
    assert_eq!(body, json!({"restartRequired": true}));
    assert_eq!(sent(&memory), ["POST /api/v3/system/backup/restore/7"]);
}

#[test]
fn backups_restore_file_uploads_the_archive_under_its_file_name() {
    let memory = memory();
    respond_restore(&memory, "/api/v3/system/backup/restore/upload");

    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("sonarr_backup_v4.0.0_2026.10.20.zip");
    std::fs::write(&archive, b"PK\x03\x04synthetic-archive").unwrap();

    let stdout = run_against(
        &memory,
        &[
            "--output",
            "csv",
            "backups",
            "restore",
            "--file",
            archive.to_str().unwrap(),
        ],
    );
    assert_eq!(stdout, "Restart Required\ntrue\n");

    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/system/backup/restore/upload");
    let RecordedBody::Multipart {
        file_name, bytes, ..
    } = &request.body
    else {
        panic!("expected a multipart upload, got {:?}", request.body);
    };
    assert_eq!(file_name, "sonarr_backup_v4.0.0_2026.10.20.zip");
    assert_eq!(bytes.as_slice(), b"PK\x03\x04synthetic-archive");
}

#[test]
fn system_restart_and_shutdown_print_sonarrs_flag() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/system/restart",
        200,
        json!({"restarting": true}),
    );
    memory.respond(
        Method::POST,
        "/api/v3/system/shutdown",
        200,
        json!({"shuttingDown": true}),
    );

    let restart = run_against(&memory, &["--output", "json", "system", "restart"]);
    let body: serde_json::Value = serde_json::from_str(&restart).expect("stdout is JSON");
    assert_eq!(body, json!({"restarting": true}));
    let shutdown = run_against(&memory, &["--output", "csv", "system", "shutdown"]);
    assert_eq!(shutdown, "Shutting Down\ntrue\n");
    assert_eq!(
        sent(&memory),
        [
            "POST /api/v3/system/restart",
            "POST /api/v3/system/shutdown"
        ]
    );
}

#[test]
fn status_badges_a_debug_build_and_names_no_platform_without_an_os() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/system/status",
        200,
        json!({"appName": "Sonarr", "isProduction": false, "isDebug": true, "isLinux": true}),
    );
    respond_api_root(&memory, 200, &fixture("v3", "api_info_v3_current"));
    let out = run_against(&memory, &["status"]);
    assert!(out.contains("Debug"), "{out}");
    assert!(!out.contains("Production"), "{out}");
    assert!(!out.contains("(linux)"), "{out}");
}
