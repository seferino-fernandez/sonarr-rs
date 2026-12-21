//! Library statistics, from Sonarr v5.

use super::{Query, SonarrClient};
use crate::request_spec::spec;
use crate::{Result, models};

/// Filters for [`Statistics::get`].
///
/// Every field is optional and is sent only when set (an empty `Vec` is not
/// sent; a list is sent as one repeated key per value). Each `*_not` flag,
/// when `true`, inverts its list: the statistics cover the series that do
/// not match it.
#[cfg(feature = "v5")]
#[derive(Clone, Debug, Default)]
pub struct StatisticsQuery {
    /// Root folder paths to restrict to (`rootFolderPaths`).
    pub root_folder_paths: Vec<String>,
    /// Whether to exclude `root_folder_paths` instead (`rootFolderPathsNot`).
    pub root_folder_paths_not: Option<bool>,
    /// Tag ids to restrict to (`tagIds`).
    pub tag_ids: Vec<models::TagId>,
    /// Whether to exclude `tag_ids` instead (`tagIdsNot`).
    pub tag_ids_not: Option<bool>,
    /// Quality profile ids to restrict to (`qualityProfileIds`).
    pub quality_profile_ids: Vec<models::QualityProfileId>,
    /// Whether to exclude `quality_profile_ids` instead
    /// (`qualityProfileIdsNot`).
    pub quality_profile_ids_not: Option<bool>,
    /// Whether to count only monitored or only unmonitored series
    /// (`monitored`).
    pub monitored: Option<bool>,
    /// Series types to restrict to (`seriesTypes`).
    pub series_types: Vec<models::SeriesTypes>,
    /// Whether to exclude `series_types` instead (`seriesTypesNot`).
    pub series_types_not: Option<bool>,
}

#[cfg(feature = "v5")]
impl StatisticsQuery {
    /// The set fields as query pairs under their wire names.
    fn query(&self) -> Query {
        Query::default()
            .many("rootFolderPaths", &self.root_folder_paths)
            .opt("rootFolderPathsNot", self.root_folder_paths_not)
            .many("tagIds", &self.tag_ids)
            .opt("tagIdsNot", self.tag_ids_not)
            .many("qualityProfileIds", &self.quality_profile_ids)
            .opt("qualityProfileIdsNot", self.quality_profile_ids_not)
            .opt("monitored", self.monitored)
            .many("seriesTypes", &self.series_types)
            .opt("seriesTypesNot", self.series_types_not)
    }
}

/// Library statistics, borrowed from [`SonarrClient::statistics`].
#[cfg(feature = "v5")]
#[derive(Clone, Copy, Debug)]
pub struct Statistics<'a> {
    client: &'a SonarrClient,
}

#[cfg(feature = "v5")]
impl SonarrClient {
    /// Library statistics. Only compiled with the off-by-default `v5`
    /// feature.
    #[must_use]
    pub const fn statistics(&self) -> Statistics<'_> {
        Statistics { client: self }
    }
}

#[cfg(feature = "v5")]
impl Statistics<'_> {
    /// `GET /api/v5/statistics`: series, season, episode and file counts
    /// across the library, optionally narrowed by the filters set in
    /// [`StatisticsQuery`]. Only the set filters are sent.
    ///
    /// Checks the server's version first and sends nothing to a server older
    /// than Sonarr v5. Only compiled with the off-by-default `v5` feature.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::Unsupported`](crate::Error::Unsupported) without
    /// sending the request when the server is older than Sonarr v5, and the
    /// error [`server_info`](super::System::server_info) returns when version
    /// detection fails.
    #[cfg(feature = "v5")]
    pub async fn get(&self, query: StatisticsQuery) -> Result<models::StatisticsResource> {
        self.client.require_v5().await?;
        self.client
            .call(spec!(GET V5 "statistics").query(&query.query().pairs()))
            .await
    }
}
