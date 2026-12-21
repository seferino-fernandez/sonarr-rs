use serde_json::json;
use sonarr_catalog::Operation;
use sonarr_catalog::ops::logs::{
    LogFileContent, LogFileRequest, Source, SourceFile, newest_log_filename,
};
use sonarr_core::Method;
use sonarr_core::models::LogFileResource;
use sonarr_core::testing::{Canned, InMemory};

use crate::common::client_for;
use crate::common::memory;

#[test]
fn the_newest_file_skips_unnamed_entries_and_ranks_a_missing_time_last() {
    assert_eq!(newest_log_filename(&[]), None);
    let files: Vec<LogFileResource> = serde_json::from_value(json!([
        {"filename": null, "lastWriteTime": "2026-09-26T20:00:00Z"},
        {"filename": "", "lastWriteTime": "2026-09-26T20:00:00Z"},
        {"filename": "old.txt", "lastWriteTime": "2026-09-25T20:00:00Z"},
        {"filename": "latest.txt", "lastWriteTime": "2026-09-26T10:00:00Z"},
        {"filename": "unknown.txt"}
    ]))
    .unwrap();
    assert_eq!(newest_log_filename(&files), Some("latest.txt"));
    assert_eq!(newest_log_filename(&files[..2]), None);
}

fn counts(file: &LogFileContent) -> (usize, usize, bool) {
    (file.total_lines, file.returned_lines, file.truncated)
}

#[test]
fn no_tail_keeps_the_whole_text() {
    let file = LogFileContent::new("sonarr.txt", "first\r\nsecond\n".to_owned(), None);
    assert_eq!(file.content, "first\r\nsecond\n");
    assert_eq!(counts(&file), (2, 2, false));
}

#[test]
fn a_zero_tail_keeps_nothing() {
    let file = LogFileContent::new("sonarr.txt", "first\nsecond\n".to_owned(), Some(0));
    assert_eq!(file.content, "");
    assert_eq!(counts(&file), (2, 0, true));
}

#[test]
fn a_tail_keeps_the_last_lines_with_their_endings() {
    let file = LogFileContent::new("sonarr.txt", "first\nsecond\nthird\n".to_owned(), Some(2));
    assert_eq!(file.content, "second\nthird\n");
    assert_eq!(counts(&file), (3, 2, true));
    let crlf = LogFileContent::new("sonarr.txt", "a\r\nb\r\nc\r\n".to_owned(), Some(2));
    assert_eq!(crlf.content, "b\r\nc\r\n");
    let unterminated = LogFileContent::new("sonarr.txt", "a\nb\nc".to_owned(), Some(1));
    assert_eq!(unterminated.content, "c");
    assert_eq!(counts(&unterminated), (3, 1, true));
}

#[test]
fn a_tail_longer_than_the_file_keeps_the_whole_text() {
    let file = LogFileContent::new("sonarr.txt", "first\nsecond".to_owned(), Some(3));
    assert_eq!(file.content, "first\nsecond");
    assert_eq!(counts(&file), (2, 2, false));
    let empty = LogFileContent::new("sonarr.txt", String::new(), Some(0));
    assert_eq!(counts(&empty), (0, 0, false));
}

#[test]
fn log_file_content_serializes_in_camel_case() {
    let file = LogFileContent::new("sonarr.txt", "first\nsecond".to_owned(), Some(1));
    assert_eq!(
        serde_json::to_value(file).unwrap(),
        json!({
            "filename": "sonarr.txt",
            "totalLines": 2,
            "returnedLines": 1,
            "truncated": true,
            "content": "second"
        })
    );
}

fn serve(memory: &InMemory, route: &str, body: Canned) {
    memory.respond_with(Method::GET, route, body);
}

fn paths(memory: &InMemory) -> Vec<String> {
    memory
        .requests()
        .into_iter()
        .map(|request| request.path)
        .collect()
}

#[tokio::test]
async fn reading_without_a_filename_reads_the_newest_application_log() {
    let memory = memory();
    let files = json!([
        {"filename": "sonarr.0.txt", "lastWriteTime": "2026-09-25T20:00:00Z"},
        {"filename": "sonarr.txt", "lastWriteTime": "2026-09-26T20:00:00Z"}
    ]);
    serve(&memory, "/api/v3/log/file", Canned::json(200, &files));
    serve(
        &memory,
        "/api/v3/log/file/{filename}",
        Canned::text(200, "one\ntwo\nthree\n"),
    );
    let request = LogFileRequest {
        filename: None,
        tail: Some(1),
    };
    let file = SourceFile::call(&client_for(&memory), (Source::App, request))
        .await
        .unwrap();
    assert_eq!(file.filename, "sonarr.txt");
    assert_eq!(file.content, "three\n");
    assert_eq!(counts(&file), (3, 1, true));
    assert_eq!(
        paths(&memory),
        ["/api/v3/log/file", "/api/v3/log/file/sonarr.txt"]
    );
}

#[tokio::test]
async fn reading_a_named_update_log_lists_no_files() {
    let memory = memory();
    serve(
        &memory,
        "/api/v3/log/file/update/{filename}",
        Canned::text(200, "updated\n"),
    );
    let request = LogFileRequest {
        filename: Some("upgrade.txt".to_owned()),
        tail: None,
    };
    let file = SourceFile::call(&client_for(&memory), (Source::Update, request))
        .await
        .unwrap();
    assert_eq!(
        (file.filename.as_str(), file.content.as_str()),
        ("upgrade.txt", "updated\n")
    );
    assert_eq!(paths(&memory), ["/api/v3/log/file/update/upgrade.txt"]);
}

#[tokio::test]
async fn reading_the_newest_update_log_lists_the_update_logs() {
    let memory = memory();
    let files = json!([{"filename": "upgrade.txt"}]);
    serve(
        &memory,
        "/api/v3/log/file/update",
        Canned::json(200, &files),
    );
    serve(
        &memory,
        "/api/v3/log/file/update/{filename}",
        Canned::text(200, "updated\n"),
    );
    let file = SourceFile::call(
        &client_for(&memory),
        (Source::Update, LogFileRequest::default()),
    )
    .await
    .unwrap();
    assert_eq!(file.filename, "upgrade.txt");
    assert_eq!(
        paths(&memory),
        [
            "/api/v3/log/file/update",
            "/api/v3/log/file/update/upgrade.txt"
        ]
    );
}

#[tokio::test]
async fn reading_the_newest_log_when_none_is_listed_is_not_found() {
    let memory = memory();
    for route in ["/api/v3/log/file", "/api/v3/log/file/update"] {
        serve(&memory, route, Canned::json(200, &json!([])));
    }
    let client = client_for(&memory);
    let app = SourceFile::call(&client, (Source::App, LogFileRequest::default()))
        .await
        .unwrap_err();
    assert_eq!(app.public_message(), "Log file (newest) not found.");
    let update = SourceFile::call(&client, (Source::Update, LogFileRequest::default()))
        .await
        .unwrap_err();
    assert_eq!(
        update.public_message(),
        "Update log file (newest) not found."
    );
}
