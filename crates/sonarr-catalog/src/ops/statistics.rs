//! Library-wide statistics.

use sonarr_core::SonarrClient;
use sonarr_core::client::StatisticsQuery;
use sonarr_core::models::StatisticsResource;

use crate::{Operation, Spec};

/// Shows library-wide series, season, episode and file counts.
pub struct Get;

impl Operation for Get {
    type Params = StatisticsQuery;
    type Output = StatisticsResource;
    const SPEC: Spec = spec! {
        cli: (
            "statistics",
            "get",
            "Library-wide series, season, episode and file counts (Sonarr v5)"
        ),
        mcp: (
            "sonarr_get_statistics",
            "Get statistics",
            "Library-wide series, season, episode and file counts, optionally filtered (Sonarr v5)"
        ),
        policy: READ,
        view: STATISTICS,
    };

    async fn call(
        client: &SonarrClient,
        query: StatisticsQuery,
    ) -> sonarr_core::Result<StatisticsResource> {
        client.statistics().get(query).await
    }
}
