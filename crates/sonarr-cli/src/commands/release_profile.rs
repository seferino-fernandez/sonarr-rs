//! `sonarr release-profiles`: read and write release profiles.

use std::io::Read;
use std::slice;

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::release_profiles;
use sonarr_core::SonarrClient;
use sonarr_core::models::ReleaseProfileResource;

use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flag, flat, opt};
use crate::utils::input::read_json;

/// `release-profiles` subcommands.
#[derive(Subcommand)]
pub(crate) enum ReleaseProfileCommand {
    /// List all release profiles.
    List,
    /// Show a single release profile by id.
    Get {
        /// Release profile id.
        id: sonarr_core::models::ReleaseProfileId,
    },
    /// Create a release profile from a JSON file (or `-` for stdin).
    Create {
        /// Path to a JSON resource, or `-` to read stdin.
        source: String,
    },
    /// Replace a release profile from JSON (must include its id); file or `-` for stdin.
    Update {
        /// Path to a JSON resource, or `-` to read stdin.
        source: String,
    },
    /// Delete a release profile by id.
    Delete {
        /// Release profile id.
        id: sonarr_core::models::ReleaseProfileId,
    },
}

/// A `release-profiles` subcommand with its JSON input already read and parsed.
pub(crate) enum Request<'a> {
    /// `release-profiles create`.
    Create(ReleaseProfileResource),
    /// `release-profiles update`.
    Update(ReleaseProfileResource),
    /// A subcommand that reads no JSON input.
    Other(&'a ReleaseProfileCommand),
}

/// Reads and parses a `release-profiles` subcommand's JSON input. Runs before
/// configuration is read, so malformed `SOURCE` JSON fails without touching
/// config or Sonarr.
pub(crate) fn prepare<'a>(
    command: &'a ReleaseProfileCommand,
    stdin: &mut dyn Read,
) -> crate::error::Result<Request<'a>> {
    Ok(match command {
        ReleaseProfileCommand::Create { source } => {
            Request::Create(read_json(source, "release profile JSON", stdin)?)
        }
        ReleaseProfileCommand::Update { source } => {
            Request::Update(read_json(source, "release profile JSON", stdin)?)
        }
        other @ (ReleaseProfileCommand::List
        | ReleaseProfileCommand::Get { .. }
        | ReleaseProfileCommand::Delete { .. }) => Request::Other(other),
    })
}

/// Sends a prepared `release-profiles` request.
pub(crate) async fn run(
    request: Request<'_>,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    match request {
        Request::Create(profile) => {
            let created = release_profiles::Create::call(client, profile).await?;
            Ok(Outcome::detail(move |format, out| {
                output::emit(&profile_object(&created), format, None, out)
            }))
        }
        Request::Update(profile) => {
            let updated = release_profiles::Update::call(client, profile).await?;
            Ok(Outcome::detail(move |format, out| {
                output::emit(&profile_object(&updated), format, None, out)
            }))
        }
        Request::Other(command) => run_command(command, client).await,
    }
}

/// Runs a `release-profiles` subcommand that reads no JSON input.
async fn run_command(
    command: &ReleaseProfileCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match command {
        ReleaseProfileCommand::List => {
            let profiles = release_profiles::List::call(client, ()).await?;
            Outcome::list(move |format, out| render(&profiles, format, out))
        }
        ReleaseProfileCommand::Get { id } => {
            let profile = release_profiles::Get::call(client, *id).await?;
            Outcome::detail(move |format, out| {
                output::emit(&profile_object(&profile), format, None, out)
            })
        }
        ReleaseProfileCommand::Delete { id } => {
            release_profiles::Delete::call(client, *id).await?;
            Outcome::Receipt(Receipt::with_ids("delete", "Release Profile", &[*id]))
        }
        // Read in [`prepare`] and sent by [`run`].
        ReleaseProfileCommand::Create { .. } | ReleaseProfileCommand::Update { .. } => {
            return Err(crate::error::CliError::not_sent_here());
        }
    })
}

fn render(
    profiles: &[ReleaseProfileResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&ReleaseProfileView { profiles }, output, None, out)
}

fn profile_object(profile: &ReleaseProfileResource) -> impl output::Render {
    output::Object {
        value: profile,
        view: ReleaseProfileView {
            profiles: slice::from_ref(profile),
        },
    }
}

struct ReleaseProfileView<'a> {
    profiles: &'a [ReleaseProfileResource],
}
impl output::Render for ReleaseProfileView<'_> {
    type Data = [ReleaseProfileResource];
    fn data(&self) -> &Self::Data {
        self.profiles
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["ID", "Name", "Enabled", "IndexerID"];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let profiles = self.profiles;
        profiles
            .iter()
            .map(|p| {
                vec![
                    opt(p.id.as_ref()),
                    flat(p.name.as_ref()),
                    flag(p.enabled.as_ref(), mode.is_table()),
                    // No indexer means every indexer, which Sonarr writes as 0.
                    p.indexer_id
                        .map_or(0, sonarr_core::models::IndexerId::get)
                        .to_string(),
                ]
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No release profiles.")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn release_profile_noun_is_wired() {
        let cli = crate::cli::Cli::command();
        let noun = cli
            .get_subcommands()
            .find(|c| c.get_name() == "release-profiles")
            .expect("release-profile noun present");
        let actions: Vec<&str> = noun
            .get_subcommands()
            .map(clap::Command::get_name)
            .collect();
        for action in ["list", "get", "create", "update", "delete"] {
            assert!(actions.contains(&action), "missing action {action}");
        }
    }
}
