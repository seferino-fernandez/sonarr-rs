//! Application log entries and the application and updater log files.

use std::fmt;

use tokio::io::AsyncWrite;

use super::SonarrClient;
use crate::request_spec::{RequestSpec, spec};
use crate::requests::Paging;
use crate::{Result, models};

/// Logs, borrowed from [`SonarrClient::logs`].
#[derive(Clone, Copy, Debug)]
pub struct Logs<'a> {
    client: &'a SonarrClient,
}

/// One log file to download, from [`Logs::file`] or [`Logs::update_file`].
#[must_use = "a log file downloads nothing until `write_to` is awaited"]
pub struct LogFileDownload<'a> {
    client: &'a SonarrClient,
    spec: RequestSpec,
}

impl fmt::Debug for LogFileDownload<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LogFileDownload")
            .field("route", &self.spec.route)
            .field("segments", &self.spec.segments)
            .finish_non_exhaustive()
    }
}

impl SonarrClient {
    /// Logs: the entries Sonarr logged and the files it wrote them to.
    #[must_use]
    pub const fn logs(&self) -> Logs<'_> {
        Logs { client: self }
    }
}

impl<'a> Logs<'a> {
    /// `GET /api/v3/log`: one page of log entries, only those at `level` and
    /// above when it is set.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::InvalidInput`](crate::Error::InvalidInput) without sending a
    /// request when `paging` sets a page or page size of 0.
    pub async fn list(
        &self,
        paging: Paging,
        level: Option<models::LogLevel>,
    ) -> Result<models::LogResourcePagingResource> {
        let query = paging
            .query()?
            .opt("level", level.map(|level| level.as_str().to_owned()));
        self.client
            .call(spec!(GET V3 "log").query(&query.pairs()))
            .await
    }

    /// `GET /api/v3/log/file`: the application log files.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn files(&self) -> Result<Vec<models::LogFileResource>> {
        self.client.call(spec!(GET V3 "log" "file")).await
    }

    /// `GET /api/v3/log/file/update`: the updater log files.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn update_files(&self) -> Result<Vec<models::LogFileResource>> {
        self.client.call(spec!(GET V3 "log" "file" "update")).await
    }

    /// The application log file `name`, from `GET /api/v3/log/file/{name}`.
    pub fn file(&self, name: impl Into<String>) -> LogFileDownload<'a> {
        LogFileDownload {
            client: self.client,
            spec: spec!(GET V3 "log" "file" {filename = name.into()}),
        }
    }

    /// The updater log file `name`, from
    /// `GET /api/v3/log/file/update/{name}`.
    pub fn update_file(&self, name: impl Into<String>) -> LogFileDownload<'a> {
        LogFileDownload {
            client: self.client,
            spec: spec!(GET V3 "log" "file" "update" {filename = name.into()}),
        }
    }
}

impl LogFileDownload<'_> {
    /// Streams the file's raw bytes into `writer`, returning how many were
    /// written. The download is limited by the transfer timeout rather than
    /// the request timeout.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::Io`](crate::Error::Io)
    /// when writing to `writer` fails.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future part-way leaves `writer` holding the bytes
    /// written so far.
    pub async fn write_to<W>(self, writer: &mut W) -> Result<u64>
    where
        W: AsyncWrite + Unpin + Send,
    {
        self.client
            .transport()
            .transfer(self.spec)
            .await?
            .write_to(writer)
            .await
    }
}
