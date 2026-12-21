//! Indexer releases: interactive search, grabs and title parsing.

use sonarr_core::SonarrClient;
use sonarr_core::models::{EpisodeId, IndexerId, ParseResource, ReleaseResource, SeriesId};

use crate::{Operation, Spec};

/// What to search indexers for.
#[derive(Clone, Copy, Debug)]
pub struct ReleaseSearch {
    /// Series id.
    pub series_id: SeriesId,
    /// Only this episode.
    pub episode_id: Option<EpisodeId>,
    /// Only this season.
    pub season_number: Option<i32>,
}

/// Searches indexers for releases of a series.
pub struct Search;

impl Operation for Search {
    type Params = ReleaseSearch;
    type Output = Vec<ReleaseResource>;
    const SPEC: Spec = spec! {
        cli: (
            "releases",
            "search",
            "Search indexers for releases of a series (optionally an episode/season)"
        ),
        mcp: (
            "sonarr_search_releases",
            "Search releases",
            "Interactive indexer search for releases of a series (optionally an episode/season); may be slow"
        ),
        policy: SEARCH,
        view: RELEASES,
    };

    async fn call(
        client: &SonarrClient,
        search: ReleaseSearch,
    ) -> sonarr_core::Result<Self::Output> {
        client
            .releases()
            .search(search.series_id, search.episode_id, search.season_number)
            .await
    }
}

/// Searches indexers with Sonarr's decision on each release.
#[cfg(feature = "v5")]
pub struct Decisions;

#[cfg(feature = "v5")]
impl Operation for Decisions {
    type Params = ReleaseSearch;
    type Output = Vec<sonarr_core::models::v5::ReleaseResource>;
    const SPEC: Spec = spec! {
        cli: (
            "releases",
            "decisions",
            "Search indexers like `search`, with Sonarr's decision and rejection reasons per release (Sonarr v5)"
        ),
        mcp: (
            "sonarr_list_release_decisions",
            "List release decisions",
            "Interactive indexer search for releases of a series (optionally an episode/season), with Sonarr's decision and typed rejection reasons per release (Sonarr v5); may be slow"
        ),
        policy: SEARCH,
        view: RELEASE_DECISIONS,
    };

    async fn call(
        client: &SonarrClient,
        search: ReleaseSearch,
    ) -> sonarr_core::Result<Self::Output> {
        client
            .releases()
            .decisions(search.series_id, search.episode_id, search.season_number)
            .await
    }
}

/// Grabs a release found by a search, by its guid and indexer.
pub struct Grab;

impl Operation for Grab {
    type Params = (String, IndexerId);
    type Output = ReleaseResource;
    const SPEC: Spec = spec! {
        cli: (
            "releases",
            "grab",
            "Grab a release (guid + indexer-id from a search row)"
        ),
        mcp: (
            "sonarr_grab_release",
            "Grab release",
            "Grab a release found by sonarr_search_releases, by its `guid` and `indexer_id`"
        ),
        policy: EXTERNAL_ACTION,
        view: RELEASES,
    };

    async fn call(
        client: &SonarrClient,
        (guid, indexer_id): (String, IndexerId),
    ) -> sonarr_core::Result<ReleaseResource> {
        client.releases().grab(guid, indexer_id).await
    }
}

/// Parses a release title, and optionally a path, the way Sonarr would.
pub struct Parse;

impl Operation for Parse {
    type Params = (String, Option<String>);
    type Output = ParseResource;
    const SPEC: Spec = spec! {
        cli: (
            "releases",
            "parse",
            "Show how Sonarr parses a release title: matched series and episodes, quality, languages and custom-format score (read-only; grabs nothing)"
        ),
        mcp: (
            "sonarr_parse_title",
            "Parse release title",
            "Show how Sonarr parses a release title: the matched series and episodes, quality, languages and custom format score. Grabs nothing; a result without `series` matched no library series"
        ),
        policy: READ,
        view: PARSE,
    };

    async fn call(
        client: &SonarrClient,
        (title, path): (String, Option<String>),
    ) -> sonarr_core::Result<ParseResource> {
        client.releases().parse(&title, path.as_deref()).await
    }
}
