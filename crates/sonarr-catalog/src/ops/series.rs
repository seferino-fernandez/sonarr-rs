//! The series library.

use std::ops::Range;

use sonarr_core::client::SeriesRange;
#[cfg(feature = "v5")]
use sonarr_core::models::SeasonResource;
use sonarr_core::models::{
    AddImportListExclusion, DeleteFiles, LanguageProfileId, QualityProfileId,
    RenameEpisodeResource, SeriesId, SeriesResource, TvdbId,
};
use sonarr_core::requests::{SeriesAdd, SeriesBulkDelete, SeriesBulkEdit};
use sonarr_core::{Error, SonarrClient};

use crate::{Operation, Spec};

/// Which series to list.
#[derive(Clone, Debug, Default)]
pub struct ListParams {
    /// Only the series with this TVDB id.
    pub tvdb_id: Option<i32>,
    /// Include season images.
    pub include_season_images: Option<bool>,
}

/// Lists every series in the library.
pub struct List;

impl Operation for List {
    type Params = ListParams;
    type Output = Vec<SeriesResource>;
    const SPEC: Spec = spec! {
        cli: ("series", "list", "List every series in the library"),
        mcp: none,
        policy: READ,
        view: SERIES,
    };

    async fn call(client: &SonarrClient, params: ListParams) -> sonarr_core::Result<Self::Output> {
        client
            .series()
            .list(params.tvdb_id, params.include_season_images)
            .await
    }
}

/// Which part of the series list to read.
#[derive(Clone, Debug, Default)]
pub struct ListPageParams {
    /// Which series to list.
    pub list: ListParams,
    /// The positions in the list to keep, counted from zero.
    pub range: Range<usize>,
}

/// Lists part of the library, with the total.
///
/// Sonarr does not page its series, so this reads the whole list and decodes
/// only the part asked for.
pub struct ListPage;

impl Operation for ListPage {
    type Params = ListPageParams;
    type Output = SeriesRange;
    const SPEC: Spec = spec! {
        cli: none,
        mcp: (
            "sonarr_list_series",
            "List series",
            "List series in the library (paged; compact summary unless verbose)"
        ),
        policy: READ,
        view: SERIES_PAGE,
    };

    async fn call(
        client: &SonarrClient,
        params: ListPageParams,
    ) -> sonarr_core::Result<SeriesRange> {
        let ListPageParams { list, range } = params;
        client
            .series()
            .list_range(list.tvdb_id, list.include_season_images, range)
            .await
    }
}

/// Which series to show.
#[derive(Clone, Copy, Debug)]
pub struct GetParams {
    /// Series id.
    pub id: SeriesId,
    /// Include season images.
    pub include_season_images: Option<bool>,
}

/// Shows one series.
pub struct Get;

impl Operation for Get {
    type Params = GetParams;
    type Output = SeriesResource;
    const SPEC: Spec = spec! {
        cli: ("series", "get", "Show a single series by id"),
        mcp: ("sonarr_get_series", "Get series", "Get a single series by id"),
        policy: READ,
        view: SERIES,
    };

    async fn call(client: &SonarrClient, params: GetParams) -> sonarr_core::Result<SeriesResource> {
        client
            .series()
            .get_with(params.id, params.include_season_images)
            .await
    }
}

/// Searches for series to add, by a lookup term.
pub struct Lookup;

impl Operation for Lookup {
    type Params = String;
    type Output = Vec<SeriesResource>;
    const SPEC: Spec = spec! {
        cli: ("series", "lookup", "Search TVDB/indexers for series to add"),
        mcp: (
            "sonarr_lookup_series",
            "Lookup series",
            "Search TVDB for series to add by a title, `tvdb:<id>` or `imdb:tt<id>`; the results' `tvdbId` is what sonarr_add_series takes. Changes nothing"
        ),
        policy: SEARCH,
        view: SERIES,
    };

    async fn call(client: &SonarrClient, term: String) -> sonarr_core::Result<Self::Output> {
        client.series().lookup(&term).await
    }
}

/// How [`Add`] finds the series to add.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddLookup {
    /// The first series a free-text lookup returns.
    FirstMatch(String),
    /// The series with this TVDB id; anything else the lookup returns is
    /// refused.
    Tvdb(TvdbId),
}

/// The series to add and how to add it.
#[derive(Clone, Debug)]
pub struct AddParams {
    /// How to find the series.
    pub lookup: AddLookup,
    /// Quality profile id.
    pub quality_profile_id: QualityProfileId,
    /// Root folder path.
    pub root_folder: String,
    /// Language profile id, on Sonarr v3 servers.
    pub language_profile_id: Option<LanguageProfileId>,
    /// Monitor the series after adding it.
    pub monitored: bool,
}

/// Adds a series found by a lookup to the library.
pub struct Add;

impl Operation for Add {
    type Params = AddParams;
    type Output = SeriesResource;
    const SPEC: Spec = spec! {
        cli: ("series", "add", "Add a series found via lookup to the library"),
        mcp: (
            "sonarr_add_series",
            "Add series",
            "Add the series with this TVDB id to the library. Find the id with sonarr_lookup_series; the add fails when Sonarr's TVDB lookup returns no series with exactly that id"
        ),
        policy: EXTERNAL_CREATE,
        view: SERIES,
    };

    async fn call(client: &SonarrClient, params: AddParams) -> sonarr_core::Result<SeriesResource> {
        let series = client.series();
        let found = match params.lookup {
            AddLookup::FirstMatch(term) => series
                .lookup(&term)
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| Error::NotFound {
                    kind: "Series matching",
                    id: format!("{term:?}"),
                    response: None,
                })?,
            AddLookup::Tvdb(tvdb_id) => series
                .lookup(&format!("tvdb:{tvdb_id}"))
                .await?
                .into_iter()
                .find(|found| found.tvdb_id == Some(tvdb_id.get()))
                .ok_or_else(|| Error::NotFound {
                    kind: "Series with TVDB id",
                    id: tvdb_id.to_string(),
                    response: None,
                })?,
        };
        let request = SeriesAdd::from_lookup(
            found,
            params.quality_profile_id,
            params.root_folder,
            params.language_profile_id,
            params.monitored,
        );
        series.add(request).await
    }
}

/// A whole series to save over the stored one.
#[derive(Clone, Debug)]
pub struct UpdateParams {
    /// The series to replace.
    pub id: SeriesId,
    /// The whole series, as fetched and edited.
    pub series: SeriesResource,
    /// Move the series' files when its path changes.
    pub move_files: bool,
}

/// Replaces a series with a whole edited copy.
pub struct Update;

impl Operation for Update {
    type Params = UpdateParams;
    type Output = SeriesResource;
    const SPEC: Spec = spec! {
        cli: (
            "series",
            "update",
            "Replace a series from a complete JSON object (id read from the body)",
            long: "Replace a series from a complete JSON object (id read from the body).\n\nEdit the JSON object from `sonarr --output json series get <ID>` and pass it directly to `update`. With `--move-files`, Sonarr moves the files when the path changes, so the command asks first."
        ),
        mcp: (
            "sonarr_update_series",
            "Update series",
            "Replace a series with a whole `resource`, as sonarr_get_series returns it, edited; it keeps its `id`. `move_files` moves the files when the path changes, and only then is the call confirmed"
        ),
        policy: DESTRUCTIVE_UPDATE,
        view: SERIES,
    };

    /// Only a call that may move files is confirmed; the rest edits the record.
    fn needs_confirmation(params: &UpdateParams) -> bool {
        params.move_files
    }

    async fn call(
        client: &SonarrClient,
        params: UpdateParams,
    ) -> sonarr_core::Result<SeriesResource> {
        client
            .series()
            .update(params.id, params.series, params.move_files.then_some(true))
            .await
    }
}

/// Sets whether a series is monitored.
pub struct SetMonitored;

impl Operation for SetMonitored {
    type Params = (SeriesId, bool);
    type Output = SeriesResource;
    const SPEC: Spec = spec! {
        cli: ("series", "monitor", "Set whether a series is monitored"),
        mcp: (
            "sonarr_set_series_monitored",
            "Set series monitored",
            "Set whether a series is monitored"
        ),
        policy: CLOSED_UPDATE,
        view: SERIES,
    };

    async fn call(
        client: &SonarrClient,
        (id, monitored): (SeriesId, bool),
    ) -> sonarr_core::Result<SeriesResource> {
        client.series().set_monitored(id, monitored).await
    }
}

/// Sets series and season monitoring across series.
pub struct SeasonPass;

impl Operation for SeasonPass {
    type Params = sonarr_core::requests::SeasonPass;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: (
            "series",
            "season-pass",
            "Set series and season monitoring across series (season pass)",
            long: "Set series and season monitoring across series (season pass).\n\nA `monitoringOptions.monitor` value also makes Sonarr rewrite episode monitoring for each listed series and recompute its season flags."
        ),
        mcp: (
            "sonarr_set_season_monitoring",
            "Set season monitoring",
            "Set series and season monitoring across series (season pass). Without `monitor`, only the listed series and season flags change and episodes are left unchanged. A `monitor` option also rewrites episode monitoring for each listed series and recomputes all of its season flags from the result (`none` also unmonitors the series; `skip` saves no changes at all)"
        ),
        policy: CLOSED_UPDATE,
        view: RECEIPT,
    };

    async fn call(
        client: &SonarrClient,
        pass: sonarr_core::requests::SeasonPass,
    ) -> sonarr_core::Result<()> {
        client.series().season_pass(pass).await
    }
}

/// Updates one season of a series.
#[cfg(feature = "v5")]
pub struct UpdateSeason;

#[cfg(feature = "v5")]
impl Operation for UpdateSeason {
    type Params = (SeriesId, SeasonResource);
    type Output = SeasonResource;
    const SPEC: Spec = spec! {
        cli: (
            "series",
            "season-update",
            "Update one season's settings, such as monitoring (Sonarr v5)"
        ),
        mcp: (
            "sonarr_update_season",
            "Update season",
            "Update one season of a series, e.g. its monitoring (Sonarr v5); pass the season object with its seasonNumber"
        ),
        policy: CLOSED_UPDATE,
        view: SEASON,
    };

    async fn call(
        client: &SonarrClient,
        (series_id, season): (SeriesId, SeasonResource),
    ) -> sonarr_core::Result<SeasonResource> {
        client.series().update_season(series_id, season).await
    }
}

/// Which series to delete and what else to remove.
#[derive(Clone, Copy, Debug)]
pub struct DeleteParams {
    /// Series id.
    pub id: SeriesId,
    /// Also delete the series' files from disk.
    pub delete_files: DeleteFiles,
    /// Also exclude the series from import lists.
    pub add_import_list_exclusion: AddImportListExclusion,
}

/// Deletes a series.
pub struct Delete;

impl Operation for Delete {
    type Params = DeleteParams;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("series", "delete", "Delete a series"),
        mcp: (
            "sonarr_delete_series",
            "Delete series",
            "Delete a series, optionally removing its files from disk and adding it to the import-list exclusions"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(client: &SonarrClient, params: DeleteParams) -> sonarr_core::Result<()> {
        client
            .series()
            .delete(
                params.id,
                params.delete_files,
                params.add_import_list_exclusion,
            )
            .await
    }
}

/// Edits settings for several series at once.
pub struct BulkEdit;

impl Operation for BulkEdit {
    type Params = SeriesBulkEdit;
    type Output = Vec<SeriesResource>;
    const SPEC: Spec = spec! {
        cli: ("series", "bulk-edit", "Edit settings for several series at once"),
        mcp: (
            "sonarr_bulk_edit_series",
            "Bulk edit series",
            "Apply the same settings to several series by id; give at least one setting. `move_files` moves the files to a new `root_folder`"
        ),
        policy: DESTRUCTIVE_UPDATE,
        view: SERIES,
    };

    async fn call(
        client: &SonarrClient,
        editor: SeriesBulkEdit,
    ) -> sonarr_core::Result<Self::Output> {
        client.series().bulk_edit(editor).await
    }
}

/// Deletes several series at once.
pub struct BulkDelete;

impl Operation for BulkDelete {
    type Params = SeriesBulkDelete;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("series", "bulk-delete", "Delete several series at once"),
        mcp: (
            "sonarr_bulk_delete_series",
            "Bulk delete series",
            "Bulk-delete several series, optionally deleting files or adding exclusions"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(client: &SonarrClient, editor: SeriesBulkDelete) -> sonarr_core::Result<()> {
        client.series().bulk_delete(editor).await
    }
}

/// Previews the file renames Sonarr would apply to a series, optionally one
/// season.
pub struct RenamePreview;

impl Operation for RenamePreview {
    type Params = (SeriesId, Option<i32>);
    type Output = Vec<RenameEpisodeResource>;
    const SPEC: Spec = spec! {
        cli: (
            "series",
            "rename-preview",
            "Preview the file renames Sonarr would apply to a series"
        ),
        mcp: (
            "sonarr_preview_series_rename",
            "Preview series rename",
            "Preview the file renames Sonarr would apply to a series"
        ),
        policy: READ,
        view: RENAME_PREVIEW,
    };

    async fn call(
        client: &SonarrClient,
        (series_id, season_number): (SeriesId, Option<i32>),
    ) -> sonarr_core::Result<Self::Output> {
        client
            .series()
            .rename_preview(series_id, season_number)
            .await
    }
}
