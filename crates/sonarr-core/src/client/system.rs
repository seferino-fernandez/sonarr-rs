//! Server status, health, scheduled tasks, updates, restart and shutdown.

use super::{SonarrClient, resource_not_found};
use crate::request_spec::spec;
use crate::{Result, ServerInfo, models};

/// The server itself, borrowed from [`SonarrClient::system`].
#[derive(Clone, Copy, Debug)]
pub struct System<'a> {
    client: &'a SonarrClient,
}

impl SonarrClient {
    /// The server: its status and versions, health, tasks and updates.
    #[must_use]
    pub const fn system(&self) -> System<'_> {
        System { client: self }
    }
}

impl System<'_> {
    /// `GET /api/v3/system/status`: the server's version, OS and runtime.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn status(&self) -> Result<models::SystemResource> {
        self.client.call(spec!(GET V3 "system" "status")).await
    }

    /// `GET /api`: the API versions the server serves, current and
    /// deprecated.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn api_info(&self) -> Result<models::ApiInfoResource> {
        self.client.api_root().await.map(|(info, _)| info)
    }

    /// The server's application version and API versions, detected once per
    /// client and shared by its clones.
    ///
    /// Reads `GET /api`, taking `app_version` from its `X-Application-Version`
    /// header. When that header is absent, or `GET /api` fails with anything
    /// not listed under Errors, `app_version` falls back to
    /// [`status`](Self::status)'s `version`, and is `None` if that fails too.
    /// Such a `GET /api` failure still returns `Ok`, with `api_current: None`
    /// and no deprecated versions; that result is not cached, so the next
    /// call retries. Concurrent first calls share one detection, and errors
    /// are never cached.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Authentication`](crate::Error::Authentication) when
    /// Sonarr rejects the API key, and
    /// [`Error::RateLimited`](crate::Error::RateLimited) when Sonarr responds
    /// with HTTP 429.
    pub async fn server_info(&self) -> Result<ServerInfo> {
        self.client.server_info().await
    }

    /// `GET /api/v3/health`: the active health-check warnings.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn health(&self) -> Result<Vec<models::HealthResource>> {
        self.client.call(spec!(GET V3 "health")).await
    }

    /// `GET /api/v3/diskspace`: free and total space per mounted root.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn disk_space(&self) -> Result<Vec<models::DiskSpaceResource>> {
        self.client.call(spec!(GET V3 "diskspace")).await
    }

    /// `GET /api/v3/system/task`: the scheduled tasks.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn tasks(&self) -> Result<Vec<models::TaskResource>> {
        self.client.call(spec!(GET V3 "system" "task")).await
    }

    /// `GET /api/v3/system/task/{id}`: one scheduled task.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    pub async fn task(&self, id: models::TaskId) -> Result<models::TaskResource> {
        self.client
            .call(spec!(GET V3 "system" "task" {id}))
            .await
            .map_err(|error| resource_not_found(error, "Task", &id))
    }

    /// `GET /api/v3/update`: the available application updates.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn updates(&self) -> Result<Vec<models::UpdateResource>> {
        self.client.call(spec!(GET V3 "update")).await
    }

    /// `POST /api/v3/system/restart`: restarts Sonarr.
    ///
    /// Sonarr schedules the restart and answers first; this method does not
    /// wait for Sonarr to come back.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still restart.
    pub async fn restart(&self) -> Result<models::SystemRestartResource> {
        self.client.call(spec!(POST V3 "system" "restart")).await
    }

    /// `POST /api/v3/system/shutdown`: shuts Sonarr down.
    ///
    /// Sonarr schedules the shutdown and answers first.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still shut down.
    pub async fn shutdown(&self) -> Result<models::SystemShutdownResource> {
        self.client.call(spec!(POST V3 "system" "shutdown")).await
    }
}
