use serde_json::json;
use sonarr_catalog::Operation;
use sonarr_catalog::ops::backups::{Restore, RestoreSource};
use sonarr_core::Method;
use sonarr_core::models::BackupId;
use sonarr_core::testing::{InMemory, RecordedBody};

use crate::common::client_for;
use crate::common::memory;

fn restore_route(memory: &InMemory, route: &str) {
    memory.respond(Method::POST, route, 200, json!({"restartRequired": true}));
}

#[tokio::test]
async fn restoring_a_held_backup_posts_its_id() {
    let memory = memory();
    restore_route(&memory, "/api/v3/system/backup/restore/{id}");
    let source = RestoreSource::Backup(BackupId::try_from(7).unwrap());
    let restored = Restore::call(&client_for(&memory), source).await.unwrap();
    assert_eq!(restored.restart_required, Some(true));
    let [request] = memory.requests().try_into().unwrap();
    assert_eq!(request.path, "/api/v3/system/backup/restore/7");
    assert_eq!(request.body, RecordedBody::None);
}

#[cfg(feature = "cli")]
#[tokio::test]
async fn restoring_an_archive_uploads_the_file_under_its_name() {
    let memory = memory();
    restore_route(&memory, "/api/v3/system/backup/restore/upload");
    let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let source = RestoreSource::Upload {
        file_name: "sonarr_backup.zip".to_owned(),
        archive: std::fs::File::open(manifest).unwrap(),
    };
    let restored = Restore::call(&client_for(&memory), source).await.unwrap();
    assert_eq!(restored.restart_required, Some(true));
    let [request] = memory.requests().try_into().unwrap();
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::POST, "/api/v3/system/backup/restore/upload")
    );
    assert_eq!(
        request.body,
        RecordedBody::Multipart {
            field: "restore".to_owned(),
            file_name: "sonarr_backup.zip".to_owned(),
            bytes: std::fs::read(manifest).unwrap(),
        }
    );
}
