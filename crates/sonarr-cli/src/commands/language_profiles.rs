//! `sonarr language-profiles`: language profiles (Sonarr v3 only).

use std::slice;

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::language_profiles;
use sonarr_core::SonarrClient;
use sonarr_core::models::LanguageProfileResource;

use crate::output::{self, Outcome, OutputFormat, flag, flat, opt};

/// `language-profiles` subcommands.
#[derive(Subcommand)]
pub(crate) enum LanguageProfilesCommand {
    /// List all language profiles.
    List,
    /// Show a single language profile by id.
    Get {
        /// Language profile id.
        id: sonarr_core::models::LanguageProfileId,
    },
}

/// Runs a `language-profiles` subcommand.
pub(crate) async fn run(
    command: &LanguageProfilesCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match command {
        LanguageProfilesCommand::List => {
            let profiles = language_profiles::List::call(client, ()).await?;
            Outcome::list(move |format, out| render_language(&profiles, format, out))
        }
        LanguageProfilesCommand::Get { id } => {
            let profile = language_profiles::Get::call(client, *id).await?;
            Outcome::detail(move |format, out| {
                output::emit(&profile_object(&profile), format, None, out)
            })
        }
    })
}

fn render_language(
    profiles: &[LanguageProfileResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&RenderLanguageView { profiles }, output, None, out)
}

fn profile_object(profile: &LanguageProfileResource) -> impl output::Render {
    output::Object {
        value: profile,
        view: RenderLanguageView {
            profiles: slice::from_ref(profile),
        },
    }
}

struct RenderLanguageView<'a> {
    profiles: &'a [LanguageProfileResource],
}
impl output::Render for RenderLanguageView<'_> {
    type Data = [LanguageProfileResource];
    fn data(&self) -> &Self::Data {
        self.profiles
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["ID", "Name", "UpgradeAllowed"];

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
                    flag(p.upgrade_allowed.as_ref(), mode.is_table()),
                ]
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No language profiles.")
    }
}
