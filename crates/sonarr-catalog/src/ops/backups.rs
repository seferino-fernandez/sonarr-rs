//! Backups of Sonarr's database and settings.

use sonarr_core::SonarrClient;
use sonarr_core::models::{BackupId, BackupResource, BackupRestoreResource};

use crate::{Operation, Spec};

/// Lists the available backups.
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<BackupResource>;
    const SPEC: Spec = spec! {
        cli: ("backups", "list", "List available backups"),
        mcp: (
            "sonarr_list_backups",
            "List backups",
            "List available backups"
        ),
        policy: READ,
        view: BACKUPS,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.backups().list().await
    }
}

/// Deletes one backup.
pub struct Delete;

impl Operation for Delete {
    type Params = BackupId;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("backups", "delete", "Delete one backup"),
        mcp: (
            "sonarr_delete_backup",
            "Delete backup",
            "Delete one backup by id"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(client: &SonarrClient, id: BackupId) -> sonarr_core::Result<()> {
        client.backups().delete(id).await
    }
}

/// The backup to restore.
#[derive(Debug)]
pub enum RestoreSource {
    /// A backup Sonarr already holds.
    Backup(BackupId),
    /// An archive uploaded from a local file.
    #[cfg(feature = "cli")]
    Upload {
        /// The archive's file name; Sonarr checks its extension.
        file_name: String,
        /// The open archive, streamed as the request is sent.
        archive: std::fs::File,
    },
}

/// Restores a backup Sonarr holds or an uploaded archive.
///
/// Sonarr loads the restored data only when it next restarts.
pub struct Restore;

impl Operation for Restore {
    type Params = RestoreSource;
    type Output = BackupRestoreResource;
    const SPEC: Spec = spec! {
        cli: (
            "backups",
            "restore",
            "Restore a backup by id, or from an archive file with `--file`. Sonarr does not restart itself: run `sonarr system restart` afterwards"
        ),
        mcp: (
            "sonarr_restore_backup",
            "Restore backup",
            "Restore a backup by id over the current database and settings. Sonarr loads it only after sonarr_restart_system; restoring an uploaded archive is CLI-only"
        ),
        policy: DESTRUCTIVE_UPDATE,
        view: BACKUP_RESTORE,
    };

    async fn call(
        client: &SonarrClient,
        source: RestoreSource,
    ) -> sonarr_core::Result<BackupRestoreResource> {
        match source {
            RestoreSource::Backup(id) => client.backups().restore(id).await,
            #[cfg(feature = "cli")]
            RestoreSource::Upload { file_name, archive } => {
                let archive = tokio::fs::File::from_std(archive);
                client.backups().upload_restore(archive, file_name).await
            }
        }
    }
}
