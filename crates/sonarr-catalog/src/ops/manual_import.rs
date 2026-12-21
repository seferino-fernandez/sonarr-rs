//! Manual import of files Sonarr did not import on its own.

use sonarr_core::SonarrClient;
use sonarr_core::client::ManualImportQuery;
use sonarr_core::models::{
    CommandResource, ImportMode, ManualImportFile, ManualImportReprocessResource,
    ManualImportResource,
};

use crate::{Operation, Spec};

/// Lists manual-import candidates for a folder or download.
pub struct List;

impl Operation for List {
    type Params = ManualImportQuery;
    type Output = Vec<ManualImportResource>;
    const SPEC: Spec = spec! {
        cli: (
            "manual-import",
            "list",
            "List manual-import candidate files for a folder or download"
        ),
        mcp: (
            "sonarr_list_manual_import",
            "List manual import",
            "List the files Sonarr could import by hand from a folder, a download or a series, with the series, episodes, quality and rejections it detected. The first step of a manual import: list, optionally reprocess, commit, then poll the command"
        ),
        policy: READ,
        view: MANUAL_IMPORT,
    };

    async fn call(
        client: &SonarrClient,
        query: ManualImportQuery,
    ) -> sonarr_core::Result<Self::Output> {
        client.manual_import().list(query).await
    }
}

/// Re-evaluates edited manual-import items without importing them.
pub struct Reprocess;

impl Operation for Reprocess {
    type Params = Vec<ManualImportReprocessResource>;
    type Output = Vec<ManualImportReprocessResource>;
    const SPEC: Spec = spec! {
        cli: (
            "manual-import",
            "reprocess",
            "Re-evaluate edited manual-import items and print them with Sonarr's updated matches and rejections. Imports nothing"
        ),
        mcp: (
            "sonarr_reprocess_manual_import",
            "Reprocess manual import",
            "Re-evaluate manual-import candidates after editing their `seriesId`, `episodeIds`, quality, languages or release group; returns them with updated matches and rejections. Imports nothing"
        ),
        policy: READ,
        view: MANUAL_IMPORT,
    };

    async fn call(
        client: &SonarrClient,
        items: Vec<ManualImportReprocessResource>,
    ) -> sonarr_core::Result<Self::Output> {
        client.manual_import().reprocess(items).await
    }
}

/// Queues Sonarr's manual import of the given files.
pub struct Commit;

impl Operation for Commit {
    type Params = (Vec<ManualImportFile>, ImportMode);
    type Output = CommandResource;
    const SPEC: Spec = spec! {
        cli: (
            "manual-import",
            "commit",
            "Queue Sonarr's `ManualImport` command for a JSON array of items. The import runs in the background; follow it with `commands get <id>`"
        ),
        mcp: (
            "sonarr_commit_manual_import",
            "Commit manual import",
            "Import manual-import candidates. Each needs a `path`, a series (`seriesId`, else `series.id`) and episodes (`episodeIds`, else the ids of `episodes`). Returns the queued command; poll sonarr_get_command for the outcome"
        ),
        policy: DESTRUCTIVE_EXTERNAL_ACTION,
        view: COMMANDS,
        queued: true,
    };

    async fn call(
        client: &SonarrClient,
        (files, import_mode): (Vec<ManualImportFile>, ImportMode),
    ) -> sonarr_core::Result<CommandResource> {
        client.manual_import().run(files, import_mode).await
    }
}
