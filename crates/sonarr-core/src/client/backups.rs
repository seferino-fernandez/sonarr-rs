//! Backups of Sonarr's database and settings, and restoring from them.

use tokio::io::AsyncRead;

use super::{SonarrClient, resource_not_found};
use crate::request_spec::spec;
use crate::{Result, models};

/// Backups, borrowed from [`SonarrClient::backups`].
#[derive(Clone, Copy, Debug)]
pub struct Backups<'a> {
    client: &'a SonarrClient,
}

impl SonarrClient {
    /// Backups: listing, deleting and restoring them.
    #[must_use]
    pub const fn backups(&self) -> Backups<'_> {
        Backups { client: self }
    }
}

impl Backups<'_> {
    /// `GET /api/v3/system/backup`: the available backups.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn list(&self) -> Result<Vec<models::BackupResource>> {
        self.client.call(spec!(GET V3 "system" "backup")).await
    }

    /// `DELETE /api/v3/system/backup/{id}`: deletes one backup.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id or a
    /// backup whose file is gone.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn delete(&self, id: models::BackupId) -> Result<()> {
        self.client
            .send(spec!(DELETE V3 "system" "backup" {id}))
            .await
            .map(drop)
            .map_err(|error| resource_not_found(error, "Backup", &id))
    }

    /// `POST /api/v3/system/backup/restore/{id}`: restores an existing
    /// backup.
    ///
    /// Sonarr does not restart itself: the restored backup takes effect after
    /// [`System::restart`](super::System::restart), which this method never
    /// calls.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn restore(&self, id: models::BackupId) -> Result<models::BackupRestoreResource> {
        self.client
            .call(spec!(POST V3 "system" "backup" "restore" {id}))
            .await
            .map_err(|error| resource_not_found(error, "Backup", &id))
    }

    /// `POST /api/v3/system/backup/restore/upload`: restores from `archive`,
    /// sent as a `multipart/form-data` file named `file_name`.
    ///
    /// `archive` is streamed, such as from a `tokio::fs::File`, so it is never
    /// held in memory whole. The upload is limited by the transfer timeout
    /// rather than the request timeout.
    ///
    /// Sonarr checks `file_name`'s extension (`.zip`, `.db` or `.xml`); this
    /// method checks neither the extension nor the size. Like
    /// [`restore`](Self::restore), it never restarts Sonarr.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::Api`](crate::Error::Api)
    /// with Sonarr's status and message: 400 `file must be provided`, or 415
    /// `Invalid extension, must be one of: .zip, .db, .xml`.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future part-way through the upload leaves the restore
    /// unsent; dropping it after the upload completes does not undo it.
    pub async fn upload_restore<R>(
        &self,
        archive: R,
        file_name: impl Into<String>,
    ) -> Result<models::BackupRestoreResource>
    where
        R: AsyncRead + Send + 'static,
    {
        let spec = spec!(POST V3 "system" "backup" "restore" "upload").upload(
            "restore",
            file_name.into(),
            archive,
        );
        let route = spec.route;
        self.client
            .transport()
            .transfer(spec)
            .await?
            .json(route)
            .await
    }
}
