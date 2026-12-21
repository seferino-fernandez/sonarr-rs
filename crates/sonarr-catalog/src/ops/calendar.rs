//! The episode calendar.

use sonarr_core::SonarrClient;
use sonarr_core::client::CalendarQuery;
use sonarr_core::models::EpisodeResource;

use crate::{Operation, Spec};

/// Lists episodes airing between two dates.
pub struct List;

impl Operation for List {
    type Params = CalendarQuery;
    type Output = Vec<EpisodeResource>;
    const SPEC: Spec = spec! {
        cli: (
            "calendar",
            "list",
            "Show the episode calendar (defaults to today through +7 days)"
        ),
        mcp: (
            "sonarr_list_calendar",
            "List calendar",
            "List episodes airing between `start` and `end` (today to seven days on when both are omitted); `tags` keeps series with those tag ids or labels"
        ),
        policy: READ,
        view: EPISODES,
    };

    async fn call(
        client: &SonarrClient,
        query: CalendarQuery,
    ) -> sonarr_core::Result<Self::Output> {
        client.calendar().list(query).await
    }
}
