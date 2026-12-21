//! Episodes of library series.

use sonarr_core::SonarrClient;
use sonarr_core::client::EpisodeQuery;
use sonarr_core::models::{EpisodeId, EpisodeResource};

use crate::{Operation, Spec};

/// Lists episodes by series, episode ids or episode file.
pub struct List;

impl Operation for List {
    type Params = EpisodeQuery;
    type Output = Vec<EpisodeResource>;
    const SPEC: Spec = spec! {
        cli: (
            "episodes",
            "list",
            "List episodes by series, episode ids or episode file",
            long: "List episodes by series, episode ids or episode file.\n\nSonarr needs `--series-id`, `--episode-id` or `--episode-file-id`; without one it returns an error."
        ),
        mcp: (
            "sonarr_list_episodes",
            "List episodes",
            "List episodes by series_id (optionally one season_number), episode_ids or episode_file_id; Sonarr returns an error when none is given"
        ),
        policy: READ,
        view: EPISODES,
    };

    async fn call(client: &SonarrClient, query: EpisodeQuery) -> sonarr_core::Result<Self::Output> {
        client.episodes().list(query).await
    }
}

/// Shows one episode.
pub struct Get;

impl Operation for Get {
    type Params = EpisodeId;
    type Output = EpisodeResource;
    const SPEC: Spec = spec! {
        cli: ("episodes", "get", "Show a single episode by id"),
        mcp: ("sonarr_get_episode", "Get episode", "Get a single episode by id"),
        policy: READ,
        view: EPISODES,
    };

    async fn call(client: &SonarrClient, id: EpisodeId) -> sonarr_core::Result<EpisodeResource> {
        client.episodes().get(id).await
    }
}

/// Sets whether episodes are monitored.
pub struct SetMonitored;

impl Operation for SetMonitored {
    type Params = (Vec<EpisodeId>, bool);
    type Output = Vec<EpisodeResource>;
    const SPEC: Spec = spec! {
        cli: ("episodes", "monitor", "Set whether episodes are monitored"),
        mcp: (
            "sonarr_set_episodes_monitored",
            "Set episodes monitored",
            "Set whether episodes are monitored"
        ),
        policy: CLOSED_UPDATE,
        view: EPISODES,
    };

    async fn call(
        client: &SonarrClient,
        (episode_ids, monitored): (Vec<EpisodeId>, bool),
    ) -> sonarr_core::Result<Self::Output> {
        client
            .episodes()
            .set_monitored(episode_ids, monitored)
            .await
    }
}
