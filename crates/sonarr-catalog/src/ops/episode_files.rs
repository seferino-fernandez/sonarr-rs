//! Episode files on disk.

use sonarr_core::SonarrClient;
use sonarr_core::client::EpisodeFileQuery;
use sonarr_core::models::{EpisodeFileId, EpisodeFileResource};

use crate::{Operation, Spec};

/// Lists episode files by series or episode file ids.
pub struct List;

impl Operation for List {
    type Params = EpisodeFileQuery;
    type Output = Vec<EpisodeFileResource>;
    const SPEC: Spec = spec! {
        cli: (
            "episode-files",
            "list",
            "List episode files by series or episode file ids",
            long: "List episode files by series or episode file ids.\n\nSonarr needs `--series-id` or `--episode-file-id`; without either it returns an error."
        ),
        mcp: (
            "sonarr_list_episode_files",
            "List episode files",
            "List episode files by series_id or episode_file_ids; Sonarr returns an error when neither is given"
        ),
        policy: READ,
        view: EPISODE_FILES,
    };

    async fn call(
        client: &SonarrClient,
        query: EpisodeFileQuery,
    ) -> sonarr_core::Result<Self::Output> {
        client.episode_files().list(query).await
    }
}

/// Shows one episode file.
pub struct Get;

impl Operation for Get {
    type Params = EpisodeFileId;
    type Output = EpisodeFileResource;
    const SPEC: Spec = spec! {
        cli: ("episode-files", "get", "Show a single episode file by id"),
        mcp: (
            "sonarr_get_episode_file",
            "Get episode file",
            "Get a single episode file by id"
        ),
        policy: READ,
        view: EPISODE_FILES,
    };

    async fn call(
        client: &SonarrClient,
        id: EpisodeFileId,
    ) -> sonarr_core::Result<EpisodeFileResource> {
        client.episode_files().get(id).await
    }
}

/// Updates one episode file.
pub struct Update;

impl Operation for Update {
    type Params = EpisodeFileResource;
    type Output = EpisodeFileResource;
    const SPEC: Spec = spec! {
        cli: (
            "episode-files",
            "update",
            "Update one episode file from a JSON document",
            long: "Update one episode file from a JSON document.\n\nEdit the JSON object from `sonarr --output json episode-files get <ID>` and pass it directly to `update`. Sonarr writes only three fields here: `quality` always (so omitting it clears the quality), `releaseGroup` when it is non-null, and `sceneName` when it is a scene title. It ignores `languages`, `indexerFlags` and `releaseType`; use `bulk-edit` for those."
        ),
        mcp: (
            "sonarr_update_episode_file",
            "Update episode file",
            "Update one episode file; pass the object from sonarr_get_episode_file, edited, as `resource`. Sonarr writes only `quality` (always, so omitting it clears it), `releaseGroup` (when non-null) and `sceneName` (when it is a scene title); it ignores languages, indexer flags and release type, so use sonarr_bulk_update_episode_files for those"
        ),
        policy: CLOSED_UPDATE,
        view: EPISODE_FILES,
    };

    async fn call(
        client: &SonarrClient,
        file: EpisodeFileResource,
    ) -> sonarr_core::Result<EpisodeFileResource> {
        client.episode_files().update(file).await
    }
}

/// Updates several episode files.
pub struct BulkUpdate;

impl Operation for BulkUpdate {
    type Params = Vec<EpisodeFileResource>;
    type Output = Vec<EpisodeFileResource>;
    const SPEC: Spec = spec! {
        cli: (
            "episode-files",
            "bulk-edit",
            "Update several episode files from a JSON array",
            long: "Update several episode files from a JSON array.\n\nSonarr applies only the fields present in each element (`languages`, `quality`, `releaseGroup`, `indexerFlags`, `releaseType`, and `sceneName` when it is a scene title), so a sparse `[{\"id\": 1, \"releaseGroup\": \"NTb\"}]` is valid. The returned `customFormats`, `customFormatScore` and `qualityCutoffNotMet` are computed against the first file's series; re-`get` files of other series for accurate values."
        ),
        mcp: (
            "sonarr_bulk_update_episode_files",
            "Bulk update episode files",
            "Update several episode files; pass a non-empty JSON array as `resource`. Sonarr applies only the fields present (`languages`, `quality`, `releaseGroup`, `indexerFlags`, `releaseType`, and `sceneName` when it is a scene title), so a sparse `[{\"id\":..,\"releaseGroup\":..}]` is valid. Returns the updated files; their `customFormats`, `customFormatScore` and `qualityCutoffNotMet` are computed against the first file's series, so re-get files of other series for accurate values"
        ),
        policy: CLOSED_UPDATE,
        view: EPISODE_FILES,
    };

    async fn call(
        client: &SonarrClient,
        files: Vec<EpisodeFileResource>,
    ) -> sonarr_core::Result<Self::Output> {
        client.episode_files().bulk_edit(files).await
    }
}

/// Deletes an episode file from disk.
pub struct Delete;

impl Operation for Delete {
    type Params = EpisodeFileId;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("episode-files", "delete", "Delete an episode file from disk"),
        mcp: (
            "sonarr_delete_episode_file",
            "Delete episode file",
            "Delete an episode file from disk"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(client: &SonarrClient, id: EpisodeFileId) -> sonarr_core::Result<()> {
        client.episode_files().delete(id).await
    }
}

/// Deletes several episode files from disk.
pub struct BulkDelete;

impl Operation for BulkDelete {
    type Params = Vec<EpisodeFileId>;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: (
            "episode-files",
            "bulk-delete",
            "Delete several episode files from disk",
            long: "Delete several episode files from disk.\n\nFiles from several series are deleted with one request per series."
        ),
        mcp: (
            "sonarr_bulk_delete_episode_files",
            "Bulk delete episode files",
            "Delete several episode files from disk by `ids`, one request per series"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(client: &SonarrClient, ids: Vec<EpisodeFileId>) -> sonarr_core::Result<()> {
        client.episode_files().bulk_delete(ids).await
    }
}
