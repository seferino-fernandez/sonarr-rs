//! Sonarr's background commands: reading, cancelling and queueing them.

use sonarr_core::SonarrClient;
use sonarr_core::models::{CommandId, CommandResource, EpisodeId, SeriesId};
use sonarr_core::requests::CommandRequest;

use crate::{Operation, Spec};

/// Lists active and recently completed commands.
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<CommandResource>;
    const SPEC: Spec = spec! {
        cli: ("commands", "list", "List active and recently-completed commands"),
        mcp: (
            "sonarr_list_commands",
            "List commands",
            "List active and recently-completed commands"
        ),
        policy: READ,
        view: COMMANDS,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.commands().list().await
    }
}

/// Shows one command.
pub struct Get;

impl Operation for Get {
    type Params = CommandId;
    type Output = CommandResource;
    const SPEC: Spec = spec! {
        cli: ("commands", "get", "Show a single command by id"),
        mcp: (
            "sonarr_get_command",
            "Get command",
            "Get a command by id; poll it after a queued tool until its status is completed or failed"
        ),
        policy: READ,
        view: COMMANDS,
    };

    async fn call(client: &SonarrClient, id: CommandId) -> sonarr_core::Result<CommandResource> {
        client.commands().get(id).await
    }
}

/// Cancels a queued or running command.
pub struct Cancel;

impl Operation for Cancel {
    type Params = CommandId;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("commands", "cancel", "Cancel a queued/running command"),
        mcp: (
            "sonarr_cancel_command",
            "Cancel command",
            "Cancel a queued/running command by id"
        ),
        policy: CLOSED_CREATE,
        view: RECEIPT,
    };

    async fn call(client: &SonarrClient, id: CommandId) -> sonarr_core::Result<()> {
        client.commands().cancel(id).await
    }
}

/// Searches for every monitored episode of a series.
pub struct SeriesSearch;

impl Operation for SeriesSearch {
    type Params = SeriesId;
    type Output = CommandResource;
    const SPEC: Spec = spec! {
        cli: (
            "commands",
            "series-search",
            "Search for all monitored episodes of a series"
        ),
        mcp: (
            "sonarr_search_series",
            "Search series",
            "Trigger a search for all monitored episodes of a series"
        ),
        policy: EXTERNAL_ACTION,
        view: COMMANDS,
        queued: true,
    };

    async fn call(client: &SonarrClient, id: SeriesId) -> sonarr_core::Result<CommandResource> {
        client.commands().series_search(id).await
    }
}

/// Searches for specific episodes.
pub struct EpisodeSearch;

impl Operation for EpisodeSearch {
    type Params = Vec<EpisodeId>;
    type Output = CommandResource;
    const SPEC: Spec = spec! {
        cli: ("commands", "episode-search", "Search for specific episodes"),
        mcp: (
            "sonarr_search_episodes",
            "Search episodes",
            "Trigger a search for specific episodes"
        ),
        policy: EXTERNAL_ACTION,
        view: COMMANDS,
        queued: true,
    };

    async fn call(
        client: &SonarrClient,
        ids: Vec<EpisodeId>,
    ) -> sonarr_core::Result<CommandResource> {
        client.commands().episode_search(ids).await
    }
}

/// Searches for every monitored episode of one season.
pub struct SeasonSearch;

impl Operation for SeasonSearch {
    type Params = (SeriesId, i32);
    type Output = CommandResource;
    const SPEC: Spec = spec! {
        cli: (
            "commands",
            "season-search",
            "Search for all monitored episodes of one season"
        ),
        mcp: (
            "sonarr_search_season",
            "Search season",
            "Trigger a search for all monitored episodes of one season"
        ),
        policy: EXTERNAL_ACTION,
        view: COMMANDS,
        queued: true,
    };

    async fn call(
        client: &SonarrClient,
        (series_id, season_number): (SeriesId, i32),
    ) -> sonarr_core::Result<CommandResource> {
        client
            .commands()
            .season_search(series_id, season_number)
            .await
    }
}

/// Searches for every missing monitored episode.
pub struct MissingSearch;

impl Operation for MissingSearch {
    type Params = ();
    type Output = CommandResource;
    const SPEC: Spec = spec! {
        cli: (
            "commands",
            "missing-search",
            "Search for all missing monitored episodes"
        ),
        mcp: (
            "sonarr_search_missing",
            "Search missing",
            "Trigger a search for all missing monitored episodes"
        ),
        policy: EXTERNAL_ACTION,
        view: COMMANDS,
        queued: true,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<CommandResource> {
        client.commands().missing_search().await
    }
}

/// Searches for every monitored episode below its quality cutoff.
pub struct CutoffSearch;

impl Operation for CutoffSearch {
    type Params = ();
    type Output = CommandResource;
    const SPEC: Spec = spec! {
        cli: (
            "commands",
            "cutoff-search",
            "Search for all cutoff-unmet monitored episodes"
        ),
        mcp: (
            "sonarr_search_cutoff_unmet",
            "Search cutoff unmet",
            "Trigger a search for all cutoff-unmet monitored episodes"
        ),
        policy: EXTERNAL_ACTION,
        view: COMMANDS,
        queued: true,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<CommandResource> {
        client.commands().cutoff_search().await
    }
}

/// Refreshes series metadata: one series, or every series without an id.
pub struct Refresh;

impl Operation for Refresh {
    type Params = Option<SeriesId>;
    type Output = CommandResource;
    const SPEC: Spec = spec! {
        cli: (
            "commands",
            "refresh",
            "Refresh series metadata (omit --series-id for all)"
        ),
        mcp: (
            "sonarr_refresh_series",
            "Refresh series",
            "Refresh series metadata (omit series_id for all series)"
        ),
        policy: EXTERNAL_ACTION,
        view: COMMANDS,
        queued: true,
    };

    async fn call(
        client: &SonarrClient,
        series_id: Option<SeriesId>,
    ) -> sonarr_core::Result<CommandResource> {
        client.commands().refresh_series(series_id).await
    }
}

/// Rescans series files from disk: one series, or every series without an id.
pub struct Rescan;

impl Operation for Rescan {
    type Params = Option<SeriesId>;
    type Output = CommandResource;
    const SPEC: Spec = spec! {
        cli: (
            "commands",
            "rescan",
            "Rescan series files from disk (omit --series-id for all)"
        ),
        mcp: (
            "sonarr_rescan_series",
            "Rescan series",
            "Rescan series files from disk (omit series_id for all series)"
        ),
        policy: EXTERNAL_ACTION,
        view: COMMANDS,
        queued: true,
    };

    async fn call(
        client: &SonarrClient,
        series_id: Option<SeriesId>,
    ) -> sonarr_core::Result<CommandResource> {
        client.commands().rescan_series(series_id).await
    }
}

/// Starts an immediate RSS sync across enabled indexers.
pub struct RssSync;

impl Operation for RssSync {
    type Params = ();
    type Output = CommandResource;
    const SPEC: Spec = spec! {
        cli: ("commands", "rss-sync", "Trigger an immediate RSS sync"),
        mcp: (
            "sonarr_sync_rss",
            "Sync RSS",
            "Trigger an immediate RSS sync across enabled indexers"
        ),
        policy: EXTERNAL_ACTION,
        view: COMMANDS,
        queued: true,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<CommandResource> {
        client.commands().rss_sync().await
    }
}

/// Renames a series' files to match the naming settings.
pub struct Rename;

impl Operation for Rename {
    type Params = SeriesId;
    type Output = CommandResource;
    const SPEC: Spec = spec! {
        cli: (
            "commands",
            "rename",
            "Rename a series' files to match the naming config"
        ),
        mcp: (
            "sonarr_rename_files",
            "Rename files",
            "Rename a series' files to match the naming config; sonarr_preview_series_rename shows the new names first"
        ),
        policy: DESTRUCTIVE_EXTERNAL_ACTION,
        view: COMMANDS,
        queued: true,
    };

    async fn call(client: &SonarrClient, id: SeriesId) -> sonarr_core::Result<CommandResource> {
        client.commands().rename_series(id).await
    }
}

/// Queues any Sonarr command by name.
pub struct Run;

impl Operation for Run {
    type Params = CommandRequest;
    type Output = CommandResource;
    const SPEC: Spec = spec! {
        cli: (
            "commands",
            "run",
            "Queue any Sonarr command by name (fire-and-forget; poll with `sonarr commands get`)",
            long: "Queue any Sonarr command by name (fire-and-forget; poll with `sonarr commands get`).\n\nSonarr matches NAME case-insensitively and reads per-command fields from the top level of the body, next to `name`. There is no client-side allowlist; an unknown name is rejected by Sonarr. Examples (not a closed set): `Backup`, `CheckHealth`, `DownloadedEpisodesScan` (`path`, effectively required; optional `downloadClientId`, `importMode` = auto/move/copy), `RefreshMonitoredDownloads`, `ImportListSync` (optional `definitionId`), `RenameFiles` (`seriesId`, `files` = episode-file ids). For `ManualImport` prefer `sonarr manual-import commit`."
        ),
        mcp: (
            "sonarr_run_command",
            "Run command",
            "Queue any Sonarr command by `name`, such as Backup, CheckHealth, RefreshMonitoredDownloads or DownloadedEpisodesScan (with `body` {\"path\": ...}); `body` keys are sent next to `name`. Prefer a dedicated tool when one fits. Returns the queued command"
        ),
        policy: DESTRUCTIVE_EXTERNAL_ACTION,
        view: COMMANDS,
        queued: true,
    };

    async fn call(
        client: &SonarrClient,
        command: CommandRequest,
    ) -> sonarr_core::Result<CommandResource> {
        client.commands().run(command).await
    }
}
