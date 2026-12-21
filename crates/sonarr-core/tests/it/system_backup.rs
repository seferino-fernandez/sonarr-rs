//! Integration tests for system restart and shutdown and backup restore and
//! delete on [`SonarrClient`](sonarr_core::SonarrClient).

use serde_json::json;
use sonarr_core::testing::{Canned, InMemory, RecordedBody};
use sonarr_core::{Error, Method};

use crate::common::{client_for, id, memory, only_request};

/// Checks the one request `memory` saw was `method path` with no query and
/// no body.
fn assert_sent(memory: &InMemory, method: Method, path: &str) {
    let request = only_request(memory);
    assert_eq!(
        (request.method, request.path.as_str(), request.body),
        (method, path, RecordedBody::None)
    );
    assert!(request.query.is_empty(), "{:?}", request.query);
}

#[tokio::test]
async fn system_restart_posts_and_parses_restarting() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/system/restart",
        200,
        json!({"restarting": true}),
    );

    let response = client_for(&memory).system().restart().await.unwrap();
    assert_sent(&memory, Method::POST, "/api/v3/system/restart");
    assert_eq!(response.restarting, Some(true));
    assert!(response.extra.is_empty());
}

#[tokio::test]
async fn system_shutdown_posts_and_parses_shutting_down() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/system/shutdown",
        200,
        json!({"shuttingDown": true}),
    );

    let response = client_for(&memory).system().shutdown().await.unwrap();
    assert_sent(&memory, Method::POST, "/api/v3/system/shutdown");
    assert_eq!(response.shutting_down, Some(true));
    assert!(response.extra.is_empty());
}

#[tokio::test]
async fn backup_restore_posts_the_id_and_parses_restart_required() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/system/backup/restore/{id}",
        200,
        json!({"restartRequired": true}),
    );

    let response = client_for(&memory).backups().restore(id(7)).await.unwrap();
    assert_sent(&memory, Method::POST, "/api/v3/system/backup/restore/7");
    assert_eq!(response.restart_required, Some(true));
}

#[tokio::test]
async fn backup_restore_keeps_unknown_response_fields() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/system/backup/restore/{id}",
        200,
        json!({"restartRequired": true, "futureField": "kept"}),
    );

    let response = client_for(&memory).backups().restore(id(7)).await.unwrap();
    assert_eq!(response.extra.get("futureField"), Some(&json!("kept")));
}

#[tokio::test]
async fn backup_restore_unknown_id_is_a_404_api_error() {
    let memory = memory();
    memory.respond_with(
        Method::POST,
        "/api/v3/system/backup/restore/{id}",
        Canned::text(404, ""),
    );

    let error = client_for(&memory)
        .backups()
        .restore(id(7))
        .await
        .unwrap_err();
    assert_sent(&memory, Method::POST, "/api/v3/system/backup/restore/7");
    assert!(error.is_not_found(), "{error:?}");
}

#[tokio::test]
async fn backup_delete_sends_delete_for_the_id() {
    let memory = memory();
    memory.respond(Method::DELETE, "/api/v3/system/backup/{id}", 200, json!({}));

    client_for(&memory).backups().delete(id(7)).await.unwrap();
    assert_sent(&memory, Method::DELETE, "/api/v3/system/backup/7");
}

#[tokio::test]
async fn backup_delete_unknown_id_is_a_404_api_error() {
    let memory = memory();
    memory.respond_with(
        Method::DELETE,
        "/api/v3/system/backup/{id}",
        Canned::text(404, ""),
    );

    let error = client_for(&memory)
        .backups()
        .delete(id(7))
        .await
        .unwrap_err();
    assert_sent(&memory, Method::DELETE, "/api/v3/system/backup/7");
    assert!(error.is_not_found(), "{error:?}");
}

#[tokio::test]
async fn backup_restore_upload_sends_the_archive_as_multipart_with_its_file_name() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/system/backup/restore/upload",
        200,
        json!({"restartRequired": true}),
    );

    let archive = b"PK\x03\x04synthetic-archive-bytes\x00\xff".to_vec();
    let response = client_for(&memory)
        .backups()
        .upload_restore(
            std::io::Cursor::new(archive.clone()),
            "sonarr_backup_v4.0.0_2026.10.20.zip",
        )
        .await
        .unwrap();
    assert_eq!(response.restart_required, Some(true));

    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::POST, "/api/v3/system/backup/restore/upload")
    );
    assert!(request.query.is_empty(), "{:?}", request.query);
    assert_eq!(
        request.body,
        RecordedBody::Multipart {
            field: "restore".to_owned(),
            file_name: "sonarr_backup_v4.0.0_2026.10.20.zip".to_owned(),
            bytes: archive,
        }
    );
}

#[tokio::test]
async fn backup_restore_upload_bad_extension_surfaces_the_415_message() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/system/backup/restore/upload",
        415,
        json!({"message": "Invalid extension, must be one of: .zip, .db, .xml"}),
    );

    let error = client_for(&memory)
        .backups()
        .upload_restore(&b"synthetic"[..], "backup.tar")
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::Api(ref api) if api.status() == 415),
        "expected Error::Api 415, got {error:?}"
    );
    assert_eq!(
        error.to_string(),
        "API error (415): Invalid extension, must be one of: .zip, .db, .xml"
    );
}

#[tokio::test]
async fn backup_restore_upload_missing_file_surfaces_the_400_message() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/system/backup/restore/upload",
        400,
        json!({"message": "file must be provided"}),
    );

    let error = client_for(&memory)
        .backups()
        .upload_restore(&b""[..], "backup.zip")
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::Api(ref api) if api.status() == 400),
        "expected Error::Api 400, got {error:?}"
    );
    assert_eq!(error.to_string(), "API error (400): file must be provided");
}
