//! `sonarr delay-profiles`: read and write download delay profiles.

use std::io::Read;
use std::slice;

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::delay_profiles;
use sonarr_core::SonarrClient;
use sonarr_core::models::DelayProfileResource;

use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flag, format, opt};
use crate::utils::input::read_json;

/// `delay-profiles` subcommands.
#[derive(Subcommand)]
pub(crate) enum DelayProfileCommand {
    /// List all delay profiles.
    List,
    /// Show a single delay profile by id.
    Get {
        /// Delay profile id.
        id: sonarr_core::models::DelayProfileId,
    },
    /// Create a delay profile from a JSON file (or `-` for stdin).
    Create {
        /// Path to a JSON resource, or `-` to read stdin.
        source: String,
    },
    /// Replace a delay profile from JSON (must include its id); file or `-` for stdin.
    Update {
        /// Path to a JSON resource, or `-` to read stdin.
        source: String,
    },
    /// Delete a delay profile by id.
    Delete {
        /// Delay profile id.
        id: sonarr_core::models::DelayProfileId,
    },
    /// Reorder a delay profile to evaluate after another (omit --after to move to the top).
    Reorder {
        /// Id of the profile to move.
        id: sonarr_core::models::DelayProfileId,
        /// Place it immediately after this profile id.
        #[arg(long)]
        after: Option<sonarr_core::models::DelayProfileId>,
    },
}

/// A `delay-profiles` subcommand with its JSON input already read and parsed.
pub(crate) enum Request<'a> {
    /// `delay-profiles create`.
    Create(DelayProfileResource),
    /// `delay-profiles update`.
    Update(DelayProfileResource),
    /// A subcommand that reads no JSON input.
    Other(&'a DelayProfileCommand),
}

/// Reads and parses a `delay-profiles` subcommand's JSON input. Runs before
/// configuration is read, so malformed `SOURCE` JSON fails without touching
/// config or Sonarr.
pub(crate) fn prepare<'a>(
    command: &'a DelayProfileCommand,
    stdin: &mut dyn Read,
) -> crate::error::Result<Request<'a>> {
    Ok(match command {
        DelayProfileCommand::Create { source } => {
            Request::Create(read_json(source, "delay profile JSON", stdin)?)
        }
        DelayProfileCommand::Update { source } => {
            Request::Update(read_json(source, "delay profile JSON", stdin)?)
        }
        other @ (DelayProfileCommand::List
        | DelayProfileCommand::Get { .. }
        | DelayProfileCommand::Delete { .. }
        | DelayProfileCommand::Reorder { .. }) => Request::Other(other),
    })
}

/// Sends a prepared `delay-profiles` request and renders its result.
pub(crate) async fn run(
    request: Request<'_>,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    match request {
        Request::Create(profile) => {
            let created = delay_profiles::Create::call(client, profile).await?;
            Ok(Outcome::detail(move |format, out| {
                output::emit(&profile_object(&created), format, None, out)
            }))
        }
        Request::Update(profile) => {
            let updated = delay_profiles::Update::call(client, profile).await?;
            Ok(Outcome::detail(move |format, out| {
                output::emit(&profile_object(&updated), format, None, out)
            }))
        }
        Request::Other(command) => run_command(command, client).await,
    }
}

/// Runs a `delay-profiles` subcommand that reads no JSON input.
async fn run_command(
    command: &DelayProfileCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match command {
        DelayProfileCommand::List => {
            let profiles = delay_profiles::List::call(client, ()).await?;
            Outcome::list(move |format, out| render(&profiles, format, out))
        }
        DelayProfileCommand::Get { id } => {
            let profile = delay_profiles::Get::call(client, *id).await?;
            Outcome::detail(move |format, out| {
                output::emit(&profile_object(&profile), format, None, out)
            })
        }
        DelayProfileCommand::Delete { id } => {
            delay_profiles::Delete::call(client, *id).await?;
            Outcome::Receipt(Receipt::with_ids("delete", "Delay Profile", &[*id]))
        }
        DelayProfileCommand::Reorder { id, after } => {
            let params = delay_profiles::ReorderParams {
                id: *id,
                after: *after,
            };
            let profiles = delay_profiles::Reorder::call(client, params).await?;
            Outcome::list(move |format, out| render(&profiles, format, out))
        }
        // Read in [`prepare`] and sent by [`run`].
        DelayProfileCommand::Create { .. } | DelayProfileCommand::Update { .. } => {
            return Err(crate::error::CliError::not_sent_here());
        }
    })
}

fn render(
    profiles: &[DelayProfileResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&DelayProfileView { profiles }, output, None, out)
}

fn profile_object(profile: &DelayProfileResource) -> impl output::Render {
    output::Object {
        value: profile,
        view: DelayProfileView {
            profiles: slice::from_ref(profile),
        },
    }
}

struct DelayProfileView<'a> {
    profiles: &'a [DelayProfileResource],
}
impl output::Render for DelayProfileView<'_> {
    type Data = [DelayProfileResource];
    fn data(&self) -> &Self::Data {
        self.profiles
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = [
            "ID",
            "Order",
            "Protocol",
            "Usenet",
            "Torrent",
            "UsenetDelay",
            "TorrentDelay",
        ];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let profiles = self.profiles;
        profiles
            .iter()
            .map(|p| {
                let order = if mode.is_table() {
                    format::order_or_last(p.order.as_ref())
                } else {
                    opt(p.order.as_ref())
                };
                vec![
                    opt(p.id.as_ref()),
                    order,
                    opt(p.preferred_protocol.as_ref()),
                    flag(p.enable_usenet.as_ref(), mode.is_table()),
                    flag(p.enable_torrent.as_ref(), mode.is_table()),
                    opt(p.usenet_delay.as_ref()),
                    opt(p.torrent_delay.as_ref()),
                ]
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No delay profiles.")
    }
}

#[cfg(test)]
mod tests {
    use sonarr_core::models::DelayProfileResource;

    fn rows(
        profiles: &[DelayProfileResource],
        mode: crate::output::OutputFormat,
    ) -> Vec<Vec<String>> {
        crate::output::Render::rows(&super::DelayProfileView { profiles }, mode)
    }

    fn profile_at_last() -> DelayProfileResource {
        DelayProfileResource {
            order: Some(i32::MAX),
            ..Default::default()
        }
    }

    #[test]
    fn order_sentinel_humanized_in_table_only() {
        // Order is column index 1 (ID, Order, ...).
        assert_eq!(
            rows(&[profile_at_last()], crate::output::OutputFormat::Table)[0][1],
            "last"
        );
        assert_eq!(
            rows(&[profile_at_last()], crate::output::OutputFormat::Csv)[0][1],
            "2147483647"
        );
    }

    #[test]
    fn delay_profile_noun_is_wired() {
        let cli = crate::cli::Cli::command();
        let noun = cli
            .get_subcommands()
            .find(|c| c.get_name() == "delay-profiles")
            .expect("delay-profile noun present");
        let actions: Vec<&str> = noun
            .get_subcommands()
            .map(clap::Command::get_name)
            .collect();
        for action in ["list", "get", "create", "update", "delete", "reorder"] {
            assert!(actions.contains(&action), "missing action {action}");
        }
    }
}
