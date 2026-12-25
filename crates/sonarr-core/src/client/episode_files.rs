//! Episode files on disk.

use std::collections::HashMap;

use super::{Query, SonarrClient, require_id, resource_not_found};
use crate::request_spec::spec;
use crate::{Error, Result, models};

/// Filters for [`EpisodeFiles::list`].
///
/// Every field is optional and is sent only when set (an empty `Vec` is not
/// sent). Sonarr needs `series_id` or `episode_file_ids`; without either it
/// answers HTTP 400, which comes back as [`Error::Api`].
#[derive(Clone, Debug, Default)]
pub struct EpisodeFileQuery {
    /// Series id to list episode files for (`seriesId`).
    pub series_id: Option<models::SeriesId>,
    /// Episode file ids to fetch (`episodeFileIds`, one repeated key per id).
    pub episode_file_ids: Vec<models::EpisodeFileId>,
}

impl EpisodeFileQuery {
    /// The set fields as query pairs under their wire names.
    fn query(&self) -> Query {
        Query::default()
            .opt("seriesId", self.series_id)
            .many("episodeFileIds", &self.episode_file_ids)
    }
}

/// Episode files, borrowed from [`SonarrClient::episode_files`].
#[derive(Clone, Copy, Debug)]
pub struct EpisodeFiles<'a> {
    client: &'a SonarrClient,
}

impl SonarrClient {
    /// Episode files: list, fetch, edit and delete them.
    #[must_use]
    pub const fn episode_files(&self) -> EpisodeFiles<'_> {
        EpisodeFiles { client: self }
    }
}

impl EpisodeFiles<'_> {
    /// `GET /api/v3/episodefile`: episode files matching `query`. Only the
    /// fields set in [`EpisodeFileQuery`] are sent.
    ///
    /// Sonarr needs `series_id` or `episode_file_ids`; the request is sent
    /// regardless and Sonarr's HTTP 400 comes back as [`Error::Api`].
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn list(&self, query: EpisodeFileQuery) -> Result<Vec<models::EpisodeFileResource>> {
        self.client
            .call(spec!(GET V3 "episodefile").query(&query.query().pairs()))
            .await
    }

    /// `GET /api/v3/episodefile/{id}`: a single episode file.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    pub async fn get(&self, id: models::EpisodeFileId) -> Result<models::EpisodeFileResource> {
        self.client
            .call(spec!(GET V3 "episodefile" {id}))
            .await
            .map_err(|error| resource_not_found(error, "Episode file", &id))
    }

    /// `PUT /api/v3/episodefile/{id}`: update one episode file and return
    /// the file as Sonarr re-reads it. `id` is read from the resource body;
    /// absence produces [`Error::InvalidInput`] before any request.
    ///
    /// Sonarr writes only three fields here: `quality` always (so a body
    /// without it clears the quality), `releaseGroup` when it is non-null,
    /// and `sceneName` when it is a scene title. It ignores `languages`,
    /// `indexerFlags` and `releaseType`; use
    /// [`bulk_edit`](Self::bulk_edit) for those.
    /// Start from [`get`](Self::get)'s output.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::InvalidInput`]
    /// without sending a request when the resource has no required `id`, and
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn update(
        &self,
        file: models::EpisodeFileResource,
    ) -> Result<models::EpisodeFileResource> {
        let id = require_id(file.id, "episode file")?.to_string();
        self.client
            .call(spec!(PUT V3 "episodefile" {id}).json(&file)?)
            .await
            .map_err(|error| resource_not_found(error, "Episode file", &id))
    }

    /// `PUT /api/v3/episodefile/bulk`: update many episode files and return
    /// the updated files as Sonarr sends them.
    ///
    /// Sonarr applies only the fields that are present (`languages`,
    /// `quality`, `releaseGroup`, `indexerFlags`, `releaseType`, and
    /// `sceneName` when it is a scene title), so a sparse array of `id` plus
    /// the changed fields is valid. Sonarr computes the returned
    /// `customFormats`, `customFormatScore` and `qualityCutoffNotMet` against
    /// the first file's series; re-get files of other series for accurate
    /// values.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::InvalidInput`]
    /// without sending a request when `files` is empty, which Sonarr would
    /// answer with a server error.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn bulk_edit(
        &self,
        files: Vec<models::EpisodeFileResource>,
    ) -> Result<Vec<models::EpisodeFileResource>> {
        if files.is_empty() {
            return Err(Error::invalid_input(
                "files",
                "episode file bulk update needs at least one episode file",
            ));
        }
        self.client
            .call(spec!(PUT V3 "episodefile" "bulk").json(&files)?)
            .await
    }

    /// `DELETE /api/v3/episodefile/{id}`: delete an episode file from disk.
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
    pub async fn delete(&self, id: models::EpisodeFileId) -> Result<()> {
        self.client
            .send(spec!(DELETE V3 "episodefile" {id}))
            .await
            .map(drop)
            .map_err(|error| resource_not_found(error, "Episode file", &id))
    }

    /// `DELETE /api/v3/episodefile/bulk`: delete many episode files from disk,
    /// one request per series.
    ///
    /// Sonarr resolves a single series from the first file of a bulk delete
    /// and builds every file's path under it, so a mixed-series request would
    /// orphan or misdelete files. This first looks the files up with
    /// `GET /api/v3/episodefile?episodeFileIds=...`, groups the ids by series
    /// (in order of each series' first appearance, ids in input order within
    /// a group), and sends one delete per group. Ids the lookup didn't return
    /// join the first group, so Sonarr treats them as it would in a single
    /// request. A single-series request is one lookup plus one delete.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::InvalidInput`]
    /// without sending a request when `ids` is empty, which Sonarr would
    /// answer with a server error. Returns the lookup's error, or the first
    /// group's delete error, unchanged. When a later group's delete fails,
    /// returns [`Error::PartialBulkDelete`] carrying the ids already deleted
    /// and that failure.
    ///
    /// # Cancel safety
    ///
    /// This sends more than one request. Dropping the future part-way can
    /// leave the earlier ones applied and the rest unsent.
    pub async fn bulk_delete(&self, ids: Vec<models::EpisodeFileId>) -> Result<()> {
        if ids.is_empty() {
            return Err(Error::invalid_input(
                "ids",
                "episode file bulk delete needs at least one id",
            ));
        }
        let files = self
            .list(EpisodeFileQuery {
                series_id: None,
                episode_file_ids: ids.clone(),
            })
            .await?;

        let mut deleted_ids = Vec::new();
        for (index, group) in group_ids_by_series(&ids, &files).into_iter().enumerate() {
            let resource = models::EpisodeFileListResource {
                episode_file_ids: Some(group.clone()),
                ..models::EpisodeFileListResource::default()
            };
            let result = self
                .client
                .send(spec!(DELETE V3 "episodefile" "bulk").json(&resource)?)
                .await
                .map(drop);
            match result {
                Ok(()) => deleted_ids.extend(group.into_iter().map(models::EpisodeFileId::get)),
                Err(source) if index == 0 => return Err(source),
                Err(source) => {
                    return Err(Error::PartialBulkDelete {
                        deleted_ids,
                        source: Box::new(source),
                    });
                }
            }
        }
        Ok(())
    }
}

/// Splits bulk-delete ids into one group per series, using the looked-up
/// `files` to find each id's series. Groups follow the order in which their
/// series first appears in `ids`, and ids keep their input order within a
/// group. Ids with no looked-up series join the first group; when none has
/// one, all ids form a single group. Duplicates pass through as given.
fn group_ids_by_series(
    ids: &[models::EpisodeFileId],
    files: &[models::EpisodeFileResource],
) -> Vec<Vec<models::EpisodeFileId>> {
    let series_of: HashMap<models::EpisodeFileId, models::SeriesId> = files
        .iter()
        .filter_map(|file| Some((file.id?, file.series_id?.id()?)))
        .collect();
    let mut groups: Vec<(models::SeriesId, Vec<models::EpisodeFileId>)> = Vec::new();
    for series_id in ids.iter().filter_map(|id| series_of.get(id)) {
        if !groups.iter().any(|(s, _)| s == series_id) {
            groups.push((*series_id, Vec::new()));
        }
    }
    let Some(&(first, _)) = groups.first() else {
        return vec![ids.to_vec()];
    };
    for id in ids {
        let series_id = series_of.get(id).copied().unwrap_or(first);
        if let Some((_, group)) = groups.iter_mut().find(|(s, _)| *s == series_id) {
            group.push(*id);
        }
    }
    groups.into_iter().map(|(_, group)| group).collect()
}
