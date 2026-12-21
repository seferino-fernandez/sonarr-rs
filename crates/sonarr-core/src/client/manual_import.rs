//! Manual import of files Sonarr did not import itself.

use super::{Query, SonarrClient};
use crate::request_spec::spec;
use crate::{Error, Result, models};

/// Filters candidates returned by [`ManualImport::list`].
///
/// Every filter is optional and is sent only when set, so Sonarr's own
/// defaults apply otherwise (`filterExistingFiles` defaults to `true`).
/// When `series_id` is set, Sonarr ignores `folder` and `download_id`.
#[derive(Clone, Debug, Default)]
pub struct ManualImportQuery {
    /// Folder to scan for importable files.
    pub folder: Option<String>,
    /// Download-client download id to scope candidates to.
    pub download_id: Option<String>,
    /// Series id to scope candidates to. Sonarr then ignores `folder` and
    /// `download_id`.
    pub series_id: Option<models::SeriesId>,
    /// Season number to scope a series' candidates to.
    pub season_number: Option<i32>,
    /// Whether to filter out files already imported.
    pub filter_existing_files: Option<bool>,
}

impl ManualImportQuery {
    /// The set fields as query pairs under their wire names.
    fn query(&self) -> Query {
        Query::default()
            .opt("folder", self.folder.as_ref())
            .opt("downloadId", self.download_id.as_ref())
            .opt("seriesId", self.series_id)
            .opt("seasonNumber", self.season_number)
            .opt("filterExistingFiles", self.filter_existing_files)
    }
}

/// Manual import, borrowed from [`SonarrClient::manual_import`].
#[derive(Clone, Copy, Debug)]
pub struct ManualImport<'a> {
    client: &'a SonarrClient,
}

impl SonarrClient {
    /// Manual import: list candidates, re-evaluate them and import them.
    #[must_use]
    pub const fn manual_import(&self) -> ManualImport<'_> {
        ManualImport { client: self }
    }
}

impl ManualImport<'_> {
    /// `GET /api/v3/manualimport`: candidate files for a manual import, each
    /// with the series, episodes, quality, languages, release group and
    /// rejections Sonarr detected.
    ///
    /// Each filter in `query` is sent only when set, so Sonarr's defaults
    /// apply otherwise.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn list(
        &self,
        query: ManualImportQuery,
    ) -> Result<Vec<models::ManualImportResource>> {
        self.client
            .call(spec!(GET V3 "manualimport").query(&query.query().pairs()))
            .await
    }

    /// `POST /api/v3/manualimport`: re-evaluates manual-import items after
    /// their series, episodes, quality, languages or release group change,
    /// returning them with Sonarr's refreshed season, episodes, release type,
    /// custom formats and rejections.
    ///
    /// Nothing is imported or persisted; queue the import with
    /// [`ManualImport::run`]. Sonarr returns each item's
    /// `episode_ids` as `null` in favour of the full `episodes`.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn reprocess(
        &self,
        items: Vec<models::ManualImportReprocessResource>,
    ) -> Result<Vec<models::ManualImportReprocessResource>> {
        self.client
            .call(spec!(POST V3 "manualimport").json(&items)?)
            .await
    }

    /// Queues Sonarr's `ManualImport` command (`POST /api/v3/command`) for
    /// `files`, transferring each one per `import_mode`.
    ///
    /// Returns the queued command. The import runs asynchronously, so poll
    /// [`Commands::get`](super::Commands::get) for its outcome. This never calls
    /// `POST /api/v3/manualimport`, which only re-evaluates items. Build each
    /// file from a candidate or reprocessed item with
    /// [`ManualImportFile::from_item`](models::ManualImportFile::from_item).
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`], without sending a request, when
    /// `files` is empty or a file has no non-empty path, no positive series id
    /// or no episode ids. Otherwise returns [`Error::RateLimited`] when Sonarr
    /// responds with HTTP 429 and [`Error::Api`] for another non-success
    /// response, [`Error::Http`] when the request cannot be sent or its response
    /// body cannot be read, and [`Error::Deserialization`] when a successful
    /// response body cannot be decoded.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still queue the command.
    pub async fn run(
        &self,
        files: Vec<models::ManualImportFile>,
        import_mode: models::ImportMode,
    ) -> Result<models::CommandResource> {
        if files.is_empty() {
            return Err(Error::invalid_input(
                "files",
                "manual import needs at least one file",
            ));
        }
        for (index, file) in files.iter().enumerate() {
            let Some(path) = file.path.as_deref().filter(|path| !path.is_empty()) else {
                return Err(Error::invalid_input(
                    format!("files[{index}].path"),
                    format!("manual import file {index} has no path"),
                ));
            };
            if file.series_id.is_none() {
                return Err(Error::invalid_input(
                    format!("files[{index}].seriesId"),
                    format!("manual import file {index} ({path}) has no series id"),
                ));
            }
            if file.episode_ids.as_ref().is_none_or(Vec::is_empty) {
                return Err(Error::invalid_input(
                    format!("files[{index}].episodeIds"),
                    format!("manual import file {index} ({path}) has no episode ids"),
                ));
            }
        }
        self.client
            .commands()
            .post(&serde_json::json!({
                "name": "ManualImport",
                "files": files,
                "importMode": import_mode,
            }))
            .await
    }
}
