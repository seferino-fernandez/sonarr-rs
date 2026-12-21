//! Episodes Sonarr still wants.

use sonarr_core::SonarrClient;
use sonarr_core::client::WantedCutoffQuery;
use sonarr_core::client::WantedMissingQuery;
use sonarr_core::models::EpisodeResourcePagingResource;

use super::Page;
use crate::{Operation, Spec};

/// Lists monitored episodes with no file.
pub struct Missing;

impl Operation for Missing {
    type Params = Page<WantedMissingQuery>;
    type Output = EpisodeResourcePagingResource;
    const SPEC: Spec = spec! {
        cli: ("wanted", "missing", "Monitored episodes with no file"),
        mcp: (
            "sonarr_list_wanted_missing",
            "List wanted missing",
            "List monitored episodes that have no file (paged)"
        ),
        policy: READ,
        view: EPISODE_PAGE,
    };

    async fn call(
        client: &SonarrClient,
        page: Page<WantedMissingQuery>,
    ) -> sonarr_core::Result<Self::Output> {
        client.wanted().missing(page.paging, page.query).await
    }
}

/// Lists episodes whose file is below the quality cutoff.
pub struct Cutoff;

impl Operation for Cutoff {
    type Params = Page<WantedCutoffQuery>;
    type Output = EpisodeResourcePagingResource;
    const SPEC: Spec = spec! {
        cli: ("wanted", "cutoff", "Episodes whose file is below the quality cutoff"),
        mcp: (
            "sonarr_list_wanted_cutoff",
            "List wanted cutoff",
            "List episodes whose file is below the quality cutoff (paged)"
        ),
        policy: READ,
        view: EPISODE_PAGE,
    };

    async fn call(
        client: &SonarrClient,
        page: Page<WantedCutoffQuery>,
    ) -> sonarr_core::Result<Self::Output> {
        client.wanted().cutoff_unmet(page.paging, page.query).await
    }
}
