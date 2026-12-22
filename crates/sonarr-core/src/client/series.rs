//! Series in the library.

use std::fmt;
use std::ops::Range;

use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, SeqAccess, Visitor};

use super::{Query, SonarrClient, resource_not_found};
#[cfg(feature = "v5")]
use crate::Error;
use crate::request_spec::{RequestSpec, spec};
use crate::requests::{SeasonPass, SeriesAdd, SeriesBulkDelete, SeriesBulkEdit};
use crate::{Result, models};

/// Series in the library, borrowed from [`SonarrClient::series`].
#[derive(Clone, Copy, Debug)]
pub struct Series<'a> {
    client: &'a SonarrClient,
}

/// Part of the library, from [`Series::list_range`].
///
/// Serializes with camelCase keys.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct SeriesRange {
    /// The series at the requested positions.
    pub records: Vec<models::SeriesResource>,
    /// How many series Sonarr returned, inside the range or not.
    pub total_records: usize,
}

/// Decodes the series at these positions of a JSON array and counts the rest
/// without decoding them.
struct RangeSeed(Range<usize>);

impl<'de> DeserializeSeed<'de> for RangeSeed {
    type Value = SeriesRange;

    fn deserialize<D: Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> std::result::Result<SeriesRange, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for RangeSeed {
    type Value = SeriesRange;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a list of series")
    }

    fn visit_seq<A: SeqAccess<'de>>(
        self,
        mut seq: A,
    ) -> std::result::Result<SeriesRange, A::Error> {
        let mut records = Vec::new();
        let mut total_records = 0_usize;
        loop {
            if self.0.contains(&total_records) {
                let Some(record) = seq.next_element()? else {
                    break;
                };
                records.push(record);
            } else if seq.next_element::<IgnoredAny>()?.is_none() {
                break;
            }
            total_records = total_records.saturating_add(1);
        }
        Ok(SeriesRange {
            records,
            total_records,
        })
    }
}

impl SonarrClient {
    /// Series in the library: list, look up, add, edit and delete them.
    #[must_use]
    pub const fn series(&self) -> Series<'_> {
        Series { client: self }
    }
}

/// `GET /api/v3/series`, with the parameters that are set.
fn list_spec(tvdb_id: Option<i32>, include_season_images: Option<bool>) -> RequestSpec {
    let query = Query::default()
        .opt("tvdbId", tvdb_id)
        .opt("includeSeasonImages", include_season_images);
    spec!(GET V3 "series").query(&query.pairs())
}

impl Series<'_> {
    /// `GET /api/v3/series`: every series in the library, or the one matching
    /// `tvdb_id` when set. `include_season_images` is sent only when set.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn list(
        &self,
        tvdb_id: Option<i32>,
        include_season_images: Option<bool>,
    ) -> Result<Vec<models::SeriesResource>> {
        self.client
            .call(list_spec(tvdb_id, include_season_images))
            .await
    }

    /// [`list`](Self::list), keeping only the series at the positions in
    /// `range`, counted from zero, and the total.
    ///
    /// Sonarr does not page this endpoint, so the whole library is still
    /// downloaded. The series outside `range` are counted but not decoded,
    /// which saves time and memory on a large library. A range past the end
    /// of the library, or an empty one, returns no series and the total.
    ///
    /// ```no_run
    /// # async fn run(client: sonarr_core::SonarrClient) -> sonarr_core::Result<()> {
    /// let second_page = client.series().list_range(None, None, 25..50).await?;
    /// println!("{} of {}", second_page.records.len(), second_page.total_records);
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Broken JSON syntax anywhere in the response
    /// is an error. The rest of a series outside `range` is not checked, so
    /// one that does not match [`SeriesResource`](models::SeriesResource), or
    /// whose text is not valid UTF-8, is counted like any other.
    pub async fn list_range(
        &self,
        tvdb_id: Option<i32>,
        include_season_images: Option<bool>,
        range: Range<usize>,
    ) -> Result<SeriesRange> {
        self.client
            .call_seed(list_spec(tvdb_id, include_season_images), RangeSeed(range))
            .await
    }

    /// `GET /api/v3/series/{id}`: a single series.
    ///
    /// Ids are typed, so a positive id is checked once, where it is built:
    ///
    /// ```no_run
    /// use sonarr_core::models::SeriesId;
    ///
    /// # async fn run(client: sonarr_core::SonarrClient) -> sonarr_core::Result<()> {
    /// let series = client.series().get(SeriesId::try_from(7)?).await?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// A bare integer is not an id:
    ///
    /// ```compile_fail,E0308
    /// # async fn run(client: sonarr_core::SonarrClient) -> sonarr_core::Result<()> {
    /// let series = client.series().get(7).await?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    pub async fn get(&self, id: models::SeriesId) -> Result<models::SeriesResource> {
        self.get_with(id, None).await
    }

    /// [`get`](Self::get), sending `include_season_images`
    /// (`includeSeasonImages`) when set.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    pub async fn get_with(
        &self,
        id: models::SeriesId,
        include_season_images: Option<bool>,
    ) -> Result<models::SeriesResource> {
        let query = Query::default().opt("includeSeasonImages", include_season_images);
        self.client
            .call(spec!(GET V3 "series" {id}).query(&query.pairs()))
            .await
            .map_err(|error| resource_not_found(error, "Series", &id))
    }

    /// `GET /api/v3/series/lookup?term=`: search indexers/TVDB to find shows to add.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn lookup(&self, term: &str) -> Result<Vec<models::SeriesResource>> {
        let query = Query::default().opt("term", Some(term));
        self.client
            .call(spec!(GET V3 "series" "lookup").query(&query.pairs()))
            .await
    }

    /// `POST /api/v3/series`: add a series to the library.
    ///
    /// # Examples
    ///
    /// ```
    /// use serde_json::json;
    /// use sonarr_core::models::{QualityProfileId, SeriesId};
    /// use sonarr_core::requests::SeriesAdd;
    /// use sonarr_core::testing::{InMemory, RecordedBody};
    /// use sonarr_core::{Method, SonarrClient};
    ///
    /// # #[tokio::main(flavor = "current_thread")]
    /// # async fn main() -> Result<(), sonarr_core::Error> {
    /// let memory = InMemory::new();
    /// let found = json!({"title": "Severance", "tvdbId": 371980});
    /// memory.respond(Method::GET, "/api/v3/series/lookup", 200, json!([found]));
    /// memory.respond(Method::POST, "/api/v3/series", 201, json!({"id": 7, "title": "Severance"}));
    /// let client = SonarrClient::builder().in_memory(memory.clone()).build()?;
    ///
    /// let lookup = client.series().lookup("severance").await?;
    /// let first = lookup.into_iter().next().expect("one lookup result");
    /// let quality = QualityProfileId::try_from(1)?;
    /// let add = SeriesAdd::from_lookup(first, quality, "/tv".to_owned(), None, true);
    /// let series = client.series().add(add).await?;
    /// assert_eq!(series.id, Some(SeriesId::try_from(7)?));
    ///
    /// let RecordedBody::Json(body) = &memory.requests()[1].body else {
    ///     panic!("the add sends a JSON body");
    /// };
    /// assert_eq!(body["qualityProfileId"], 1);
    /// assert_eq!(body["rootFolderPath"], "/tv");
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn add(&self, series: SeriesAdd) -> Result<models::SeriesResource> {
        self.client
            .call(spec!(POST V3 "series").json(&series)?)
            .await
    }

    /// `PUT /api/v3/series/{id}`: update a series (e.g. toggle monitoring).
    /// `move_files` (`moveFiles`) is sent only when set; with `Some(true)`
    /// Sonarr moves the files when the series path changes.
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
    pub async fn update(
        &self,
        id: models::SeriesId,
        series: models::SeriesResource,
        move_files: Option<bool>,
    ) -> Result<models::SeriesResource> {
        let query = Query::default().opt("moveFiles", move_files);
        self.client
            .call(
                spec!(PUT V3 "series" {id})
                    .query(&query.pairs())
                    .json(&series)?,
            )
            .await
            .map_err(|error| resource_not_found(error, "Series", &id))
    }

    /// Fetches a series, sets its monitored state, and updates it without moving files.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    ///
    /// # Cancel safety
    ///
    /// This sends more than one request. Dropping the future part-way can
    /// leave the earlier ones applied and the rest unsent.
    pub async fn set_monitored(
        &self,
        id: models::SeriesId,
        monitored: bool,
    ) -> Result<models::SeriesResource> {
        let mut series = self.get(id).await?;
        series.monitored = Some(monitored);
        self.update(id, series, None).await
    }

    /// `DELETE /api/v3/series/{id}`: remove a series, optionally deleting files.
    /// `addImportListExclusion=true` is sent only for
    /// [`AddImportListExclusion::Yes`](models::AddImportListExclusion::Yes),
    /// which also excludes the series from import lists.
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
    pub async fn delete(
        &self,
        id: models::SeriesId,
        delete_files: models::DeleteFiles,
        add_import_list_exclusion: models::AddImportListExclusion,
    ) -> Result<()> {
        let query = Query::default()
            .opt("deleteFiles", Some(delete_files.is_yes()))
            .opt(
                "addImportListExclusion",
                add_import_list_exclusion.is_yes().then_some(true),
            );
        self.client
            .send(spec!(DELETE V3 "series" {id}).query(&query.pairs()))
            .await
            .map(drop)
            .map_err(|error| resource_not_found(error, "Series", &id))
    }

    /// `PUT /api/v3/series/editor`: bulk-edit multiple series; returns the
    /// updated series Sonarr sends back (202). An empty 2xx body yields an
    /// empty `Vec`.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn bulk_edit(&self, editor: SeriesBulkEdit) -> Result<Vec<models::SeriesResource>> {
        self.client
            .call::<Option<Vec<_>>>(spec!(PUT V3 "series" "editor").json(&editor)?)
            .await
            .map(Option::unwrap_or_default)
    }

    /// `DELETE /api/v3/series/editor`: bulk-delete multiple series.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn bulk_delete(&self, editor: SeriesBulkDelete) -> Result<()> {
        self.client
            .send(spec!(DELETE V3 "series" "editor").json(&editor)?)
            .await
            .map(drop)
    }

    /// `POST /api/v3/seasonpass`: set series and per-season monitored flags
    /// across one or more series (season pass).
    ///
    /// With `monitoring_options` `None`, it is omitted from the body: only the
    /// listed series and season flags change and episodes are left as they
    /// are. With a `monitoring_options.monitor` value, Sonarr also rewrites
    /// episode-level monitoring for each listed series and recomputes every
    /// season flag from the result.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn season_pass(&self, pass: SeasonPass) -> Result<()> {
        self.client
            .send(spec!(POST V3 "seasonpass").json(&pass)?)
            .await
            .map(drop)
    }

    /// Previews the file renames Sonarr would apply to a series, optionally
    /// narrowed to one season, without renaming anything. Pairs with the
    /// [`Commands::rename_series`](super::Commands::rename_series) trigger. An empty
    /// list means nothing would be renamed.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::NotFound`](crate::Error::NotFound)
    /// for an unknown series.
    pub async fn rename_preview(
        &self,
        series_id: models::SeriesId,
        season_number: Option<i32>,
    ) -> Result<Vec<models::RenameEpisodeResource>> {
        let query = Query::default()
            .opt("seriesId", Some(series_id))
            .opt("seasonNumber", season_number);
        self.client
            .call(spec!(GET V3 "rename").query(&query.pairs()))
            .await
            .map_err(|error| resource_not_found(error, "Series", &series_id))
    }

    /// `PUT /api/v5/series/{id}/season`: update one season of a series (e.g.
    /// its monitoring), returning the season as Sonarr saved it. Sonarr picks
    /// the season from `season`'s `seasonNumber`, which must be set; season 0
    /// (specials) is valid. `season` is sent as given, `extra` included.
    ///
    /// Checks the server's version first and sends nothing to a server older
    /// than Sonarr v5. Only compiled with the off-by-default `v5` feature.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::InvalidInput`] without
    /// sending anything when `season` has no `seasonNumber`;
    /// [`Error::Unsupported`] without sending the request when the server is
    /// older than Sonarr v5; [`Error::NotFound`](crate::Error::NotFound) when
    /// Sonarr answers 404; and the error
    /// [`server_info`](super::System::server_info) returns when version
    /// detection fails.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    #[cfg(feature = "v5")]
    pub async fn update_season(
        &self,
        series_id: models::SeriesId,
        season: models::SeasonResource,
    ) -> Result<models::SeasonResource> {
        if season.season_number.is_none() {
            return Err(Error::invalid_input(
                "season.seasonNumber",
                "season has no seasonNumber; cannot target the update",
            ));
        }
        self.client.require_v5().await?;
        self.client
            .call(spec!(PUT V5 "series" {id = series_id} "season").json(&season)?)
            .await
            .map_err(|error| resource_not_found(error, "Series", &series_id))
    }
}
