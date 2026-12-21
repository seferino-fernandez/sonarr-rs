//! Grab, import and failure history.

use super::{Query, SonarrClient, resource_not_found};
use crate::request_spec::spec;
use crate::requests::Paging;
use crate::{Error, Result, models};

/// Filters and embeds for [`History::list`].
///
/// Every field is optional and is sent only when set (an empty `Vec` is not
/// sent; a list is sent as one repeated key per value). Every `include*` flag
/// defaults to `false` upstream.
#[derive(Clone, Debug, Default)]
pub struct HistoryQuery {
    /// Series ids to restrict to (`seriesIds`).
    pub series_ids: Vec<models::SeriesId>,
    /// Episode id to restrict to (`episodeId`).
    pub episode_id: Option<models::EpisodeId>,
    /// Whether to embed each record's series (`includeSeries`).
    pub include_series: Option<bool>,
    /// Whether to embed each record's episode (`includeEpisode`).
    pub include_episode: Option<bool>,
    /// Event types to restrict to, sent as Sonarr's integer codes
    /// (`eventType`; see [`models::EpisodeHistoryEventType::code`]).
    /// [`Other`](models::EpisodeHistoryEventType::Other) has no
    /// code and is rejected before any request.
    pub event_types: Vec<models::EpisodeHistoryEventType>,
    /// Download-client download id to restrict to (`downloadId`).
    pub download_id: Option<String>,
    /// Language ids to restrict to (`languages`). Plain integers: Sonarr's
    /// language and quality lists include `0` (unknown) and negative ids, which
    /// are valid filters.
    pub languages: Vec<i32>,
    /// Quality ids to restrict to (`quality`).
    pub quality: Vec<i32>,
}

impl HistoryQuery {
    /// The set fields as query pairs under their wire names.
    fn query(&self, paging: &Paging, event_codes: &[i32]) -> Result<Query> {
        Ok(paging
            .query()?
            .opt("includeSeries", self.include_series)
            .opt("includeEpisode", self.include_episode)
            .many("eventType", event_codes)
            .opt("episodeId", self.episode_id)
            .opt("downloadId", self.download_id.as_ref())
            .many("seriesIds", &self.series_ids)
            .many("languages", &self.languages)
            .many("quality", &self.quality))
    }
}

/// The event type and embeds of an unpaged history.
///
/// [`History::for_series`] takes one, as do `for_season` and `for_episode`
/// with the `v5` feature. An unset field is not sent, so Sonarr's default applies:
/// every event type, nothing embedded.
#[derive(Clone, Debug, Default)]
pub struct HistoryFilter {
    /// Only records of this event type (`eventType`).
    pub event_type: Option<models::EpisodeHistoryEventType>,
    /// Whether to embed each record's series.
    pub include_series: Option<bool>,
    /// Whether to embed each record's episode.
    pub include_episode: Option<bool>,
}

impl HistoryFilter {
    /// v5 history's `includeSubresources` values for the embeds asked for,
    /// `series` before `episode`.
    #[cfg(feature = "v5")]
    fn subresources(&self) -> Vec<&'static str> {
        [
            (self.include_series, "series"),
            (self.include_episode, "episode"),
        ]
        .into_iter()
        .filter_map(|(include, name)| (include == Some(true)).then_some(name))
        .collect()
    }
}

/// History, borrowed from [`SonarrClient::history`].
#[derive(Clone, Copy, Debug)]
pub struct History<'a> {
    client: &'a SonarrClient,
}

impl SonarrClient {
    /// Grab, import and failure history.
    #[must_use]
    pub const fn history(&self) -> History<'_> {
        History { client: self }
    }
}

impl History<'_> {
    /// `GET /api/v3/history`: a page of grab/import/failure history. Only the
    /// fields set in [`HistoryQuery`] are sent, so nothing is embedded unless
    /// asked for. Event types go out as Sonarr's integer codes.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::InvalidInput`]
    /// without sending a request when `paging` sets a page or page size of 0,
    /// or when `query.event_types` holds an
    /// [`Other`](models::EpisodeHistoryEventType::Other) value, which has no
    /// code.
    pub async fn list(
        &self,
        paging: Paging,
        query: HistoryQuery,
    ) -> Result<models::HistoryResourcePagingResource> {
        let event_codes = query
            .event_types
            .iter()
            .map(|event_type| {
                event_type.code().ok_or_else(|| {
                    Error::invalid_input(
                        "event_types",
                        format!("history event type `{event_type}` has no Sonarr code; cannot filter by it"),
                    )
                })
            })
            .collect::<Result<Vec<i32>>>()?;
        self.client
            .call(spec!(GET V3 "history").query(&query.query(&paging, &event_codes)?.pairs()))
            .await
    }

    /// The full, unpaged grab/import/failure history for one `series_id`.
    /// Optionally narrowed to one `season_number` and by `filter`. Unset
    /// filters are omitted from the query, so Sonarr's own defaults apply.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn for_series(
        &self,
        series_id: models::SeriesId,
        season_number: Option<i32>,
        filter: HistoryFilter,
    ) -> Result<Vec<models::HistoryResource>> {
        let query = Query::default()
            .opt("seriesId", Some(series_id))
            .opt("seasonNumber", season_number)
            .opt("eventType", filter.event_type)
            .opt("includeSeries", filter.include_series)
            .opt("includeEpisode", filter.include_episode);
        self.client
            .call(spec!(GET V3 "history" "series").query(&query.pairs()))
            .await
    }

    /// Marks a history grab (`id`) as failed, prompting Sonarr to grab an
    /// alternative release.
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
    pub async fn retry(&self, id: models::HistoryId) -> Result<()> {
        self.client
            .send(spec!(POST V3 "history" "failed" {id}))
            .await
            .map(drop)
            .map_err(|error| resource_not_found(error, "History item", &id))
    }

    /// `GET /api/v5/history/season`: the full, unpaged grab/import/failure
    /// history for one season (`season_number`) of one series (`series_id`),
    /// narrowed and embedded as `filter` asks.
    ///
    /// Checks the server's version first and sends nothing to a server older
    /// than Sonarr v5. Only compiled with the off-by-default `v5` feature.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::Unsupported`] without
    /// sending the request when the server is older than Sonarr v5, and the
    /// error [`server_info`](super::System::server_info) returns when version
    /// detection fails.
    #[cfg(feature = "v5")]
    pub async fn for_season(
        &self,
        series_id: models::SeriesId,
        season_number: i32,
        filter: HistoryFilter,
    ) -> Result<Vec<models::HistoryResource>> {
        self.client.require_v5().await?;
        let query = Query::default()
            .opt("seriesId", Some(series_id))
            .opt("seasonNumber", Some(season_number))
            .opt("eventType", filter.event_type.as_ref())
            .many("includeSubresources", filter.subresources());
        self.client
            .call(spec!(GET V5 "history" "season").query(&query.pairs()))
            .await
    }

    /// `GET /api/v5/history/episode`: the full, unpaged grab/import/failure
    /// history for one episode (`episode_id`), narrowed and embedded as
    /// `filter` asks.
    ///
    /// Checks the server's version first and sends nothing to a server older
    /// than Sonarr v5. Only compiled with the off-by-default `v5` feature.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::Unsupported`] without
    /// sending the request when the server is older than Sonarr v5, and the
    /// error [`server_info`](super::System::server_info) returns when version
    /// detection fails.
    #[cfg(feature = "v5")]
    pub async fn for_episode(
        &self,
        episode_id: models::EpisodeId,
        filter: HistoryFilter,
    ) -> Result<Vec<models::HistoryResource>> {
        self.client.require_v5().await?;
        let query = Query::default()
            .opt("episodeId", Some(episode_id))
            .opt("eventType", filter.event_type.as_ref())
            .many("includeSubresources", filter.subresources());
        self.client
            .call(spec!(GET V5 "history" "episode").query(&query.pairs()))
            .await
    }
}
