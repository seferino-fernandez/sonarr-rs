//! Episodes Sonarr still wants: missing or below the quality cutoff.

use super::{Query, SonarrClient};
use crate::request_spec::spec;
use crate::requests::Paging;
use crate::{Result, models};

/// Filters and embeds for [`Wanted::missing`].
///
/// Every field is optional and is sent only when set. Every `include*` flag
/// defaults to `false` upstream.
#[derive(Clone, Debug, Default)]
pub struct WantedMissingQuery {
    /// Whether to restrict to monitored (`true`) or unmonitored (`false`)
    /// episodes (`monitored`).
    pub monitored: Option<bool>,
    /// Whether to embed each episode's series (`includeSeries`).
    pub include_series: Option<bool>,
    /// Whether to include episode images (`includeImages`).
    pub include_images: Option<bool>,
}

impl WantedMissingQuery {
    /// The set fields as query pairs under their wire names.
    fn query(&self, paging: &Paging) -> Result<Query> {
        Ok(paging
            .query()?
            .opt("includeSeries", self.include_series)
            .opt("includeImages", self.include_images)
            .opt("monitored", self.monitored))
    }
}

/// Filters and embeds for [`Wanted::cutoff_unmet`].
///
/// Every field is optional and is sent only when set. Every `include*` flag
/// defaults to `false` upstream.
#[derive(Clone, Debug, Default)]
pub struct WantedCutoffQuery {
    /// Whether to restrict to monitored (`true`) or unmonitored (`false`)
    /// episodes (`monitored`).
    pub monitored: Option<bool>,
    /// Whether to embed each episode's series (`includeSeries`).
    pub include_series: Option<bool>,
    /// Whether to embed each episode's file (`includeEpisodeFile`).
    pub include_episode_file: Option<bool>,
    /// Whether to include episode images (`includeImages`).
    pub include_images: Option<bool>,
}

impl WantedCutoffQuery {
    /// The set fields as query pairs under their wire names.
    fn query(&self, paging: &Paging) -> Result<Query> {
        Ok(paging
            .query()?
            .opt("includeSeries", self.include_series)
            .opt("includeEpisodeFile", self.include_episode_file)
            .opt("includeImages", self.include_images)
            .opt("monitored", self.monitored))
    }
}

/// Wanted episodes, borrowed from [`SonarrClient::wanted`].
#[derive(Clone, Copy, Debug)]
pub struct Wanted<'a> {
    client: &'a SonarrClient,
}

impl SonarrClient {
    /// Wanted episodes: missing ones and ones below the quality cutoff.
    #[must_use]
    pub const fn wanted(&self) -> Wanted<'_> {
        Wanted { client: self }
    }
}

impl Wanted<'_> {
    /// `GET /api/v3/wanted/missing`: a page of wanted/missing episodes (no
    /// file). Only the fields set in [`WantedMissingQuery`] are sent, so
    /// nothing is embedded unless asked for.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::InvalidInput`](crate::Error::InvalidInput) without sending a
    /// request when `paging` sets a page or page size of 0.
    pub async fn missing(
        &self,
        paging: Paging,
        query: WantedMissingQuery,
    ) -> Result<models::EpisodeResourcePagingResource> {
        self.client
            .call(spec!(GET V3 "wanted" "missing").query(&query.query(&paging)?.pairs()))
            .await
    }

    /// `GET /api/v3/wanted/cutoff`: a page of cutoff-unmet episodes (have a
    /// file below the quality cutoff). Only the fields set in
    /// [`WantedCutoffQuery`] are sent, so nothing is embedded unless asked for.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::InvalidInput`](crate::Error::InvalidInput) without sending a
    /// request when `paging` sets a page or page size of 0.
    pub async fn cutoff_unmet(
        &self,
        paging: Paging,
        query: WantedCutoffQuery,
    ) -> Result<models::EpisodeResourcePagingResource> {
        self.client
            .call(spec!(GET V3 "wanted" "cutoff").query(&query.query(&paging)?.pairs()))
            .await
    }
}
