//! Interactive release search, grabs and title parsing.

use super::{Query, SonarrClient};
use crate::request_spec::spec;
use crate::{Error, Result, models};

/// What [`Releases::search`] searches indexers for. Sonarr searches for one
/// episode or for one season, never for a whole series.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseSearch {
    /// Releases of one episode.
    Episode(models::EpisodeId),
    /// Releases of one season of a series.
    Season {
        /// The series.
        series_id: models::SeriesId,
        /// The season; 0 is the specials.
        season_number: i32,
    },
}

impl ReleaseSearch {
    /// The search three optional filters describe: an episode alone, or a
    /// series with a season.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for every other combination. Sonarr
    /// ignores the series and season next to an episode, and rejects a series
    /// without a season.
    pub fn from_filters(
        series_id: Option<models::SeriesId>,
        episode_id: Option<models::EpisodeId>,
        season_number: Option<i32>,
    ) -> Result<Self> {
        match (series_id, episode_id, season_number) {
            (None, Some(episode_id), None) => Ok(Self::Episode(episode_id)),
            (Some(series_id), None, Some(season_number)) => Ok(Self::Season {
                series_id,
                season_number,
            }),
            _ => Err(Error::invalid_input(
                "search",
                "a release search takes an episode id alone, or a series id with a season number",
            )),
        }
    }

    /// The search as query pairs under their wire names.
    fn query(self) -> Query {
        match self {
            Self::Episode(episode_id) => Query::default().opt("episodeId", Some(episode_id)),
            Self::Season {
                series_id,
                season_number,
            } => Query::default()
                .opt("seriesId", Some(series_id))
                .opt("seasonNumber", Some(season_number)),
        }
    }
}

/// Releases, borrowed from [`SonarrClient::releases`].
#[derive(Clone, Copy, Debug)]
pub struct Releases<'a> {
    client: &'a SonarrClient,
}

impl SonarrClient {
    /// Releases: search indexers, grab a result and parse release titles.
    #[must_use]
    pub const fn releases(&self) -> Releases<'_> {
        Releases { client: self }
    }
}

impl Releases<'_> {
    /// Interactive release search for an episode or a season. This queries
    /// indexers live and may be slow.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn search(&self, search: ReleaseSearch) -> Result<Vec<models::ReleaseResource>> {
        self.client
            .call(spec!(GET V3 "release").query(&search.query().pairs()))
            .await
    }

    /// Grabs a release identified by `guid` from indexer `indexer_id` (the
    /// values come from a [`search`](Self::search) result row). Returns the release
    /// Sonarr sends back (200), which echoes the request: `guid`, `indexerId`
    /// and server defaults, not the cached release's title or quality.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::Deserialization`] when the
    /// successful response body is empty.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn grab(
        &self,
        guid: String,
        indexer_id: models::IndexerId,
    ) -> Result<models::ReleaseResource> {
        let resource = models::ReleaseResource {
            guid: Some(guid),
            indexer_id: Some(indexer_id.into()),
            ..models::ReleaseResource::default()
        };
        self.client
            .call(spec!(POST V3 "release").json(&resource)?)
            .await
    }

    /// Parses a release title into the series, episodes, quality, languages and
    /// custom-format score Sonarr would assign it. Read-only: nothing is grabbed
    /// or changed on the server.
    ///
    /// When `path` is given Sonarr parses the path instead of the title, but it
    /// still requires a non-blank `title`. A title Sonarr cannot parse, or one
    /// that matches no series, is not an error: the result then carries only
    /// `title` (and `parsed_episode_info` when parsing succeeded).
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::InvalidInput`],
    /// without sending a request, when `title` is empty or whitespace-only
    /// (Sonarr answers such a request with an empty body).
    pub async fn parse(&self, title: &str, path: Option<&str>) -> Result<models::ParseResource> {
        if title.trim().is_empty() {
            return Err(Error::invalid_input(
                "title",
                "release title is blank; cannot parse it",
            ));
        }
        let query = Query::default().opt("title", Some(title)).opt("path", path);
        self.client
            .call(spec!(GET V3 "parse").query(&query.pairs()))
            .await
    }

    /// `GET /api/v5/release`: interactive release search for an episode or a
    /// season, like [`search`](Self::search). This queries indexers live and
    /// may be slow. Each release carries Sonarr's decision on it and the
    /// typed reasons for any rejection
    /// ([`DownloadRejectionReason`](models::v5::DownloadRejectionReason)).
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
    pub async fn decisions(
        &self,
        search: ReleaseSearch,
    ) -> Result<Vec<models::v5::ReleaseResource>> {
        self.client.require_v5().await?;
        self.client
            .call(spec!(GET V5 "release").query(&search.query().pairs()))
            .await
    }
}
