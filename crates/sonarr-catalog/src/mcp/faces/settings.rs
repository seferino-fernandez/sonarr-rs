//! The settings tools: one read and one replace, keyed by section, and the
//! naming preview.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value};
use sonarr_core::client::settings::NamingExamplesQuery;
use sonarr_core::models::NamingExampleResource;

use crate::mcp::params::decode_object;
use crate::mcp::summaries::NamingExamplesSummary;
use crate::mcp::{Invalid, McpOperation, Record, SettingsSection};
use crate::ops::settings::{AnySection, NamingExamples, Sectioned, any};

/// The same value for whichever section `section` names.
const fn sectioned<T>(section: SettingsSection, value: T) -> Sectioned<T, T, T, T, T> {
    match section {
        SettingsSection::Naming => Sectioned::Naming(value),
        SettingsSection::MediaManagement => Sectioned::MediaManagement(value),
        SettingsSection::Indexer => Sectioned::Indexer(value),
        SettingsSection::DownloadClient => Sectioned::DownloadClient(value),
        SettingsSection::ImportList => Sectioned::ImportList(value),
    }
}

/// A settings section's fields; they differ by section.
type AnySettings = Map<String, Value>;

/// Arguments of `sonarr_get_settings`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetArgs {
    /// The settings section.
    pub section: SettingsSection,
}

impl McpOperation for AnySection<any::Get> {
    type Args = GetArgs;
    type Shape = ();
    type Result = Record<Self::Output, AnySettings>;

    fn params(args: GetArgs) -> Result<(Self::Params, ()), Invalid> {
        Ok((sectioned(args.section, ()), ()))
    }

    fn result(output: Self::Output, (): ()) -> Self::Result {
        Record::new(output)
    }
}

/// Arguments of `sonarr_update_settings`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateArgs {
    /// The settings section.
    pub section: SettingsSection,
    /// The whole section, as `sonarr_get_settings` returns it, edited.
    pub settings: Value,
}

impl McpOperation for AnySection<any::Update> {
    type Args = UpdateArgs;
    type Shape = ();
    type Result = Record<Self::Output, AnySettings>;

    fn params(args: UpdateArgs) -> Result<(Self::Params, ()), Invalid> {
        let value = args.settings;
        let what = "settings section";
        let params = match args.section {
            SettingsSection::Naming => Sectioned::Naming(decode_object(value, "settings", what)?),
            SettingsSection::MediaManagement => {
                Sectioned::MediaManagement(decode_object(value, "settings", what)?)
            }
            SettingsSection::Indexer => Sectioned::Indexer(decode_object(value, "settings", what)?),
            SettingsSection::DownloadClient => {
                Sectioned::DownloadClient(decode_object(value, "settings", what)?)
            }
            SettingsSection::ImportList => {
                Sectioned::ImportList(decode_object(value, "settings", what)?)
            }
        };
        Ok((params, ()))
    }

    fn result(output: Self::Output, (): ()) -> Self::Result {
        Record::new(output)
    }
}

/// Arguments of `sonarr_get_naming_examples`: a candidate naming section,
/// each field sent only when set.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NamingExamplesArgs {
    /// The naming section's id; Sonarr previews the other fields only when
    /// it is set.
    #[serde(default)]
    pub id: Option<i32>,
    /// Rename episodes on import.
    #[serde(default)]
    pub rename_episodes: Option<bool>,
    /// Replace characters filenames cannot hold.
    #[serde(default)]
    pub replace_illegal_characters: Option<bool>,
    /// How colons are replaced, as Sonarr's integer code.
    #[serde(default)]
    pub colon_replacement_format: Option<i32>,
    /// The colon replacement of the custom format.
    #[serde(default)]
    pub custom_colon_replacement_format: Option<String>,
    /// Multi-episode style, as Sonarr's integer code.
    #[serde(default)]
    pub multi_episode_style: Option<i32>,
    /// Format of standard episodes.
    #[serde(default)]
    pub standard_episode_format: Option<String>,
    /// Format of daily episodes.
    #[serde(default)]
    pub daily_episode_format: Option<String>,
    /// Format of anime episodes.
    #[serde(default)]
    pub anime_episode_format: Option<String>,
    /// Format of series folders.
    #[serde(default)]
    pub series_folder_format: Option<String>,
    /// Format of season folders.
    #[serde(default)]
    pub season_folder_format: Option<String>,
    /// Format of specials folders.
    #[serde(default)]
    pub specials_folder_format: Option<String>,
    /// Resource name.
    #[serde(default)]
    pub resource_name: Option<String>,
}

impl McpOperation for NamingExamples {
    type Args = NamingExamplesArgs;
    type Shape = ();
    type Result = Record<NamingExampleResource, NamingExamplesSummary>;

    fn params(args: NamingExamplesArgs) -> Result<(NamingExamplesQuery, ()), Invalid> {
        let query = NamingExamplesQuery {
            rename_episodes: args.rename_episodes,
            replace_illegal_characters: args.replace_illegal_characters,
            colon_replacement_format: args.colon_replacement_format,
            custom_colon_replacement_format: args.custom_colon_replacement_format,
            multi_episode_style: args.multi_episode_style,
            standard_episode_format: args.standard_episode_format,
            daily_episode_format: args.daily_episode_format,
            anime_episode_format: args.anime_episode_format,
            series_folder_format: args.series_folder_format,
            season_folder_format: args.season_folder_format,
            specials_folder_format: args.specials_folder_format,
            id: args.id,
            resource_name: args.resource_name,
        };
        Ok((query, ()))
    }

    fn result(output: NamingExampleResource, (): ()) -> Self::Result {
        Record::new(output)
    }
}
