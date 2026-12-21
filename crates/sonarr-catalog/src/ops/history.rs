//! Grab, import and failure history.

use sonarr_core::SonarrClient;
use sonarr_core::client::HistoryQuery;
#[cfg(feature = "v5")]
use sonarr_core::models::EpisodeId;
use sonarr_core::models::{HistoryId, HistoryResource, HistoryResourcePagingResource, SeriesId};

use super::Page;
use crate::{Operation, Spec};

/// Lists one page of history records.
pub struct List;

impl Operation for List {
    type Params = Page<HistoryQuery>;
    type Output = HistoryResourcePagingResource;
    const SPEC: Spec = spec! {
        cli: ("history", "list", "List history records (paged)"),
        mcp: (
            "sonarr_list_history",
            "List history",
            "List grab/import/failure history (paged); embeds each record's series and episode unless include_series / include_episode is false"
        ),
        policy: READ,
        view: HISTORY_PAGE,
    };

    async fn call(
        client: &SonarrClient,
        page: Page<HistoryQuery>,
    ) -> sonarr_core::Result<Self::Output> {
        client.history().list(page.paging, page.query).await
    }
}

pub use sonarr_core::client::HistoryFilter;

/// Which series, and optionally which season, to show history for.
#[derive(Clone, Debug)]
pub struct SeriesHistory {
    /// Series id.
    pub series_id: SeriesId,
    /// Only this season.
    pub season_number: Option<i32>,
    /// Event type and embedding.
    pub filter: HistoryFilter,
}

/// Shows the full history of one series.
pub struct Series;

impl Operation for Series {
    type Params = SeriesHistory;
    type Output = Vec<HistoryResource>;
    const SPEC: Spec = spec! {
        cli: ("history", "series", "Show full history for one series"),
        mcp: (
            "sonarr_list_history_by_series",
            "List history by series",
            "Full grab/import/failure history for one series"
        ),
        policy: READ,
        view: HISTORY,
    };

    async fn call(
        client: &SonarrClient,
        params: SeriesHistory,
    ) -> sonarr_core::Result<Self::Output> {
        client
            .history()
            .for_series(params.series_id, params.season_number, params.filter)
            .await
    }
}

/// Which season to show history for.
#[cfg(feature = "v5")]
#[derive(Clone, Debug)]
pub struct SeasonHistory {
    /// Series id.
    pub series_id: SeriesId,
    /// Season number.
    pub season_number: i32,
    /// Event type and embedding.
    pub filter: HistoryFilter,
}

/// Shows the full history of one season of a series.
#[cfg(feature = "v5")]
pub struct Season;

#[cfg(feature = "v5")]
impl Operation for Season {
    type Params = SeasonHistory;
    type Output = Vec<HistoryResource>;
    const SPEC: Spec = spec! {
        cli: (
            "history",
            "season",
            "Show full history for one season of a series (Sonarr v5)"
        ),
        mcp: (
            "sonarr_list_season_history",
            "List season history",
            "Full grab/import/failure history for one season of a series (Sonarr v5)"
        ),
        policy: READ,
        view: HISTORY,
    };

    async fn call(
        client: &SonarrClient,
        params: SeasonHistory,
    ) -> sonarr_core::Result<Self::Output> {
        client
            .history()
            .for_season(params.series_id, params.season_number, params.filter)
            .await
    }
}

/// Shows the full history of one episode.
#[cfg(feature = "v5")]
pub struct Episode;

#[cfg(feature = "v5")]
impl Operation for Episode {
    type Params = (EpisodeId, HistoryFilter);
    type Output = Vec<HistoryResource>;
    const SPEC: Spec = spec! {
        cli: ("history", "episode", "Show full history for one episode (Sonarr v5)"),
        mcp: (
            "sonarr_list_episode_history",
            "List episode history",
            "Full grab/import/failure history for one episode (Sonarr v5)"
        ),
        policy: READ,
        view: HISTORY,
    };

    async fn call(
        client: &SonarrClient,
        (episode_id, filter): (EpisodeId, HistoryFilter),
    ) -> sonarr_core::Result<Self::Output> {
        client.history().for_episode(episode_id, filter).await
    }
}

/// Marks a grab as failed, which starts a new search.
pub struct Retry;

impl Operation for Retry {
    type Params = HistoryId;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("history", "retry", "Mark a grab as failed (triggers a re-search)"),
        mcp: (
            "sonarr_retry_history_item",
            "Retry history item",
            "Mark a grab from history failed by its history id, so Sonarr searches again"
        ),
        policy: EXTERNAL_ACTION,
        view: RECEIPT,
    };

    async fn call(client: &SonarrClient, id: HistoryId) -> sonarr_core::Result<()> {
        client.history().retry(id).await
    }
}
