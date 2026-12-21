//! Episodes of the library's series.

use super::{Query, SonarrClient, resource_not_found};
use crate::request_spec::spec;
use crate::transport::deserialization;
use crate::{Result, models};

/// Filters and embeds for [`Episodes::list`].
///
/// Every field is optional and is sent only when set (an empty `Vec` is not
/// sent). Sonarr needs at least one of `series_id`, `episode_ids` or
/// `episode_file_id`; without one it answers HTTP 400, which comes back as
/// [`Error::Api`](crate::Error::Api).
#[derive(Clone, Debug, Default)]
pub struct EpisodeQuery {
    /// Series id to list episodes for (`seriesId`).
    pub series_id: Option<models::SeriesId>,
    /// Season number to narrow a series' episodes to (`seasonNumber`).
    pub season_number: Option<i32>,
    /// Episode ids to fetch (`episodeIds`, one repeated key per id).
    pub episode_ids: Vec<models::EpisodeId>,
    /// Episode file id to fetch the episodes of (`episodeFileId`).
    pub episode_file_id: Option<models::EpisodeFileId>,
    /// Whether to embed each episode's series (`includeSeries`).
    pub include_series: Option<bool>,
    /// Whether to embed each episode's file (`includeEpisodeFile`).
    pub include_episode_file: Option<bool>,
    /// Whether to include episode images (`includeImages`).
    pub include_images: Option<bool>,
}

impl EpisodeQuery {
    /// The set fields as query pairs under their wire names.
    fn query(&self) -> Query {
        Query::default()
            .opt("seriesId", self.series_id)
            .opt("seasonNumber", self.season_number)
            .many("episodeIds", &self.episode_ids)
            .opt("episodeFileId", self.episode_file_id)
            .opt("includeSeries", self.include_series)
            .opt("includeEpisodeFile", self.include_episode_file)
            .opt("includeImages", self.include_images)
    }
}

/// Episodes, borrowed from [`SonarrClient::episodes`].
#[derive(Clone, Copy, Debug)]
pub struct Episodes<'a> {
    client: &'a SonarrClient,
}

impl SonarrClient {
    /// Episodes: list and fetch them and set whether they are monitored.
    #[must_use]
    pub const fn episodes(&self) -> Episodes<'_> {
        Episodes { client: self }
    }
}

impl Episodes<'_> {
    /// `GET /api/v3/episode`: episodes matching `query`. Only the fields set
    /// in [`EpisodeQuery`] are sent.
    ///
    /// Sonarr needs at least one of `series_id`, `episode_ids` or
    /// `episode_file_id`; the request is sent regardless and Sonarr's HTTP 400
    /// comes back as [`Error::Api`](crate::Error::Api).
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn list(&self, query: EpisodeQuery) -> Result<Vec<models::EpisodeResource>> {
        self.client
            .call(spec!(GET V3 "episode").query(&query.query().pairs()))
            .await
    }

    /// `GET /api/v3/episode/{id}`: a single episode.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    pub async fn get(&self, id: models::EpisodeId) -> Result<models::EpisodeResource> {
        self.client
            .call(spec!(GET V3 "episode" {id}))
            .await
            .map_err(|error| resource_not_found(error, "Episode", &id))
    }

    /// `PUT /api/v3/episode/monitor`: set whether episodes are monitored,
    /// returning the updated episodes as Sonarr reports them.
    ///
    /// An empty success body yields an empty list.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn set_monitored(
        &self,
        episode_ids: Vec<models::EpisodeId>,
        monitored: bool,
    ) -> Result<Vec<models::EpisodeResource>> {
        let resource = models::EpisodesMonitoredResource {
            episode_ids: Some(episode_ids),
            monitored: Some(monitored),
            extra: models::UnknownFields::default(),
        };
        let response = self
            .client
            .send(spec!(PUT V3 "episode" "monitor").json(&resource)?)
            .await?;
        // This endpoint treats an empty or whitespace-only body as an empty list.
        let content = response.bytes().await?;
        if content.trim_ascii().is_empty() {
            return Ok(Vec::new());
        }
        serde_json::from_slice(&content)
            .map_err(|source| deserialization("PUT /api/v3/episode/monitor", source))
    }
}
