//! Sonarr commands: listing, cancelling and queueing them.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use sonarr_core::models::{CommandResource, EpisodeId, SeriesId};
use sonarr_core::requests::CommandRequest;

use crate::mcp::params::ids;
use crate::mcp::summaries::CommandSummary;
use crate::mcp::{Invalid, McpOperation, NoArgs, Record};
use crate::ops::commands;

list_face!(commands::List => CommandSummary);
get_face!(commands::Get => CommandSummary);
by_id_face!(commands::Cancel);

/// A queued command, as Sonarr accepted it.
type Queued = Record<CommandResource, CommandSummary>;

/// Implements the MCP face of commands queued without arguments.
macro_rules! no_args_command {
    ($($operation:ty),+ $(,)?) => {$(
        impl McpOperation for $operation {
            type Args = NoArgs;
            type Shape = ();
            type Result = Queued;

            fn params(_args: NoArgs) -> Result<((), ()), Invalid> {
                Ok(((), ()))
            }

            fn result(output: CommandResource, (): ()) -> Queued {
                Record::new(output)
            }
        }
    )+};
}

no_args_command!(
    commands::MissingSearch,
    commands::CutoffSearch,
    commands::RssSync
);

/// Arguments of a command for one series.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeriesArgs {
    /// The series' id.
    pub series_id: SeriesId,
}

/// Arguments of a command for one series, or for all of them.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OptionalSeriesArgs {
    /// The series' id; every series when omitted.
    #[serde(default)]
    pub series_id: Option<SeriesId>,
}

/// Implements the MCP face of commands for one series.
macro_rules! series_command {
    ($($operation:ty),+ $(,)?) => {$(
        impl McpOperation for $operation {
            type Args = SeriesArgs;
            type Shape = ();
            type Result = Queued;

            fn params(args: SeriesArgs) -> Result<(SeriesId, ()), Invalid> {
                Ok((args.series_id, ()))
            }

            fn result(output: CommandResource, (): ()) -> Queued {
                Record::new(output)
            }
        }
    )+};
}

series_command!(commands::SeriesSearch, commands::Rename);

/// Implements the MCP face of commands for one series or all of them.
macro_rules! optional_series_command {
    ($($operation:ty),+ $(,)?) => {$(
        impl McpOperation for $operation {
            type Args = OptionalSeriesArgs;
            type Shape = ();
            type Result = Queued;

            fn params(args: OptionalSeriesArgs) -> Result<(Option<SeriesId>, ()), Invalid> {
                Ok((args.series_id, ()))
            }

            fn result(output: CommandResource, (): ()) -> Queued {
                Record::new(output)
            }
        }
    )+};
}

optional_series_command!(commands::Refresh, commands::Rescan);

/// Arguments of `sonarr_search_episodes`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EpisodeSearchArgs {
    /// Ids of the episodes to search for; at least one.
    #[schemars(length(min = 1))]
    pub episode_ids: Vec<EpisodeId>,
}

impl McpOperation for commands::EpisodeSearch {
    type Args = EpisodeSearchArgs;
    type Shape = ();
    type Result = Queued;

    fn params(args: EpisodeSearchArgs) -> Result<(Vec<EpisodeId>, ()), Invalid> {
        Ok((ids("episode_ids", args.episode_ids)?, ()))
    }

    fn result(output: CommandResource, (): ()) -> Queued {
        Record::new(output)
    }
}

/// Arguments of `sonarr_search_season`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeasonSearchArgs {
    /// The series' id.
    pub series_id: SeriesId,
    /// The season to search for; 0 is specials.
    pub season_number: i32,
}

impl McpOperation for commands::SeasonSearch {
    type Args = SeasonSearchArgs;
    type Shape = ();
    type Result = Queued;

    fn params(args: SeasonSearchArgs) -> Result<((SeriesId, i32), ()), Invalid> {
        Ok(((args.series_id, args.season_number), ()))
    }

    fn result(output: CommandResource, (): ()) -> Queued {
        Record::new(output)
    }
}

/// Arguments of `sonarr_run_command`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RunArgs {
    /// The command's name, matched case-insensitively, such as `Backup`,
    /// `CheckHealth` or `DownloadedEpisodesScan`.
    #[schemars(length(min = 1))]
    pub name: String,
    /// The command's own fields, sent next to `name`, such as
    /// `{"path": "/downloads/x"}` for `DownloadedEpisodesScan`.
    #[serde(default)]
    pub body: Option<Value>,
}

impl McpOperation for commands::Run {
    type Args = RunArgs;
    type Shape = ();
    type Result = Queued;

    fn params(args: RunArgs) -> Result<(CommandRequest, ()), Invalid> {
        if args.name.trim().is_empty() {
            return Err(Invalid::new("name must not be empty"));
        }
        let body = match args.body {
            None | Some(Value::Null) => None,
            Some(Value::Object(body)) => Some(body),
            Some(Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_)) => {
                return Err(Invalid::new("body must be a JSON object"));
            }
        };
        Ok((CommandRequest::new(&args.name, body)?, ()))
    }

    fn result(output: CommandResource, (): ()) -> Queued {
        Record::new(output)
    }
}
