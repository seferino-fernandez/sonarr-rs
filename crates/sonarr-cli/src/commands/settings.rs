//! `sonarr settings`: read and replace Sonarr's settings sections.
//!
//! `get` prints a section; `update` reads a complete JSON resource from a
//! file (or stdin when the path is `-`), deserializes it, and PUTs it back.
//! `naming-examples` previews the rendered example filenames for the saved
//! naming settings.

use std::io::Read;

use clap::Subcommand;
use serde::Serialize;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::settings::{self, Section};
use sonarr_core::SonarrClient;
use sonarr_core::client::settings::{
    DownloadClient, ImportList, Indexer, MediaManagement, Naming, NamingExamplesQuery,
};
use sonarr_core::models::{
    DownloadClientConfigResource, ImportListConfigResource, IndexerConfigResource,
    MediaManagementConfigResource, NamingConfigResource,
};

use crate::output::detail::{DetailView, push_field};
use crate::output::{self, Outcome, OutputFormat, format};
use crate::utils::input::read_json;

/// `settings` subcommands.
#[derive(Subcommand)]
pub(crate) enum SettingsCommand {
    /// Print one settings section.
    Get {
        #[command(subcommand)]
        section: SettingsSection,
    },
    /// Replace one settings section from a JSON file (or `-` for stdin).
    Update {
        #[command(subcommand)]
        section: SectionUpdate,
    },
    /// Preview rendered example filenames.
    NamingExamples(NamingExamplesArgs),
}

/// The settings sections.
#[derive(Clone, Copy, Subcommand)]
pub(crate) enum SettingsSection {
    /// Episode and series naming formats.
    Naming,
    /// Media management (file handling).
    MediaManagement,
    /// Indexer settings (RSS and retention).
    Indexer,
    /// Download-client handling.
    DownloadClient,
    /// Import-list sync.
    ImportList,
}

/// A settings section to replace, with the JSON source to replace it from.
#[derive(Subcommand)]
pub(crate) enum SectionUpdate {
    /// Episode and series naming formats.
    Naming(SourceArgs),
    /// Media management (file handling).
    MediaManagement(SourceArgs),
    /// Indexer settings (RSS and retention).
    Indexer(SourceArgs),
    /// Download-client handling.
    DownloadClient(SourceArgs),
    /// Import-list sync.
    ImportList(SourceArgs),
}

/// Where a section's replacement comes from.
#[derive(clap::Args)]
pub(crate) struct SourceArgs {
    /// Path to a JSON settings object, or `-` to read stdin.
    source: String,
}

/// Candidate naming settings for `settings naming-examples`. Each flag is sent
/// only when given.
#[derive(clap::Args)]
pub(crate) struct NamingExamplesArgs {
    /// Naming config id. Sonarr previews the other flags only when this is
    /// non-zero.
    #[arg(long)]
    pub id: Option<i32>,
    /// Whether episodes are renamed on import.
    #[arg(long, action = clap::ArgAction::Set)]
    pub rename_episodes: Option<bool>,
    /// Whether illegal filename characters are replaced.
    #[arg(long, action = clap::ArgAction::Set)]
    pub replace_illegal_characters: Option<bool>,
    /// How colons are replaced, as Sonarr's integer code.
    #[arg(long)]
    pub colon_replacement_format: Option<i32>,
    /// Replacement text for colons when the custom format is selected.
    #[arg(long)]
    pub custom_colon_replacement_format: Option<String>,
    /// Multi-episode naming style, as Sonarr's integer code.
    #[arg(long)]
    pub multi_episode_style: Option<i32>,
    /// Format for standard episodes.
    #[arg(long)]
    pub standard_episode_format: Option<String>,
    /// Format for daily episodes.
    #[arg(long)]
    pub daily_episode_format: Option<String>,
    /// Format for anime episodes.
    #[arg(long)]
    pub anime_episode_format: Option<String>,
    /// Format for series folders.
    #[arg(long)]
    pub series_folder_format: Option<String>,
    /// Format for season folders.
    #[arg(long)]
    pub season_folder_format: Option<String>,
    /// Format for specials folders.
    #[arg(long)]
    pub specials_folder_format: Option<String>,
    /// Resource name.
    #[arg(long)]
    pub resource_name: Option<String>,
}

impl NamingExamplesArgs {
    /// The core query carrying exactly the flags given.
    fn query(&self) -> NamingExamplesQuery {
        NamingExamplesQuery {
            rename_episodes: self.rename_episodes,
            replace_illegal_characters: self.replace_illegal_characters,
            colon_replacement_format: self.colon_replacement_format,
            custom_colon_replacement_format: self.custom_colon_replacement_format.clone(),
            multi_episode_style: self.multi_episode_style,
            standard_episode_format: self.standard_episode_format.clone(),
            daily_episode_format: self.daily_episode_format.clone(),
            anime_episode_format: self.anime_episode_format.clone(),
            series_folder_format: self.series_folder_format.clone(),
            season_folder_format: self.season_folder_format.clone(),
            specials_folder_format: self.specials_folder_format.clone(),
            id: self.id,
            resource_name: self.resource_name.clone(),
        }
    }
}

/// A `settings` subcommand with its JSON input already read and parsed.
pub(crate) enum Request<'a> {
    /// `settings update naming`.
    Naming(NamingConfigResource),
    /// `settings update media-management`.
    MediaManagement(MediaManagementConfigResource),
    /// `settings update indexer`.
    Indexer(IndexerConfigResource),
    /// `settings update download-client`.
    DownloadClient(DownloadClientConfigResource),
    /// `settings update import-list`.
    ImportList(ImportListConfigResource),
    /// A subcommand that reads no JSON input.
    Other(&'a SettingsCommand),
}

/// Reads and parses a `settings update` document, from `stdin` for a `-`
/// source. Runs before configuration is read, so malformed `SOURCE` JSON
/// fails without touching config or Sonarr.
pub(crate) fn prepare<'a>(
    command: &'a SettingsCommand,
    stdin: &mut dyn Read,
) -> crate::error::Result<Request<'a>> {
    let SettingsCommand::Update { section } = command else {
        return Ok(Request::Other(command));
    };
    Ok(match section {
        SectionUpdate::Naming(args) => {
            Request::Naming(read_json(&args.source, "naming settings JSON", stdin)?)
        }
        SectionUpdate::MediaManagement(args) => Request::MediaManagement(read_json(
            &args.source,
            "media-management settings JSON",
            stdin,
        )?),
        SectionUpdate::Indexer(args) => {
            Request::Indexer(read_json(&args.source, "indexer settings JSON", stdin)?)
        }
        SectionUpdate::DownloadClient(args) => Request::DownloadClient(read_json(
            &args.source,
            "download-client settings JSON",
            stdin,
        )?),
        SectionUpdate::ImportList(args) => {
            Request::ImportList(read_json(&args.source, "import-list settings JSON", stdin)?)
        }
    })
}

/// Sends a prepared `settings` request and returns its result.
pub(crate) async fn run(
    request: Request<'_>,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    match request {
        Request::Naming(value) => update::<Naming>("Naming", value, client).await,
        Request::MediaManagement(value) => {
            update::<MediaManagement>("Media Management", value, client).await
        }
        Request::Indexer(value) => update::<Indexer>("Indexer", value, client).await,
        Request::DownloadClient(value) => {
            update::<DownloadClient>("Download Client", value, client).await
        }
        Request::ImportList(value) => update::<ImportList>("Import List", value, client).await,
        Request::Other(SettingsCommand::Get { section }) => match section {
            SettingsSection::Naming => get::<Naming>("Naming", client).await,
            SettingsSection::MediaManagement => {
                get::<MediaManagement>("Media Management", client).await
            }
            SettingsSection::Indexer => get::<Indexer>("Indexer", client).await,
            SettingsSection::DownloadClient => {
                get::<DownloadClient>("Download Client", client).await
            }
            SettingsSection::ImportList => get::<ImportList>("Import List", client).await,
        },
        Request::Other(SettingsCommand::NamingExamples(args)) => {
            let examples = settings::NamingExamples::call(client, args.query()).await?;
            Ok(Outcome::detail(move |format, out| {
                render("Naming Examples", &examples, format, out)
            }))
        }
        Request::Other(SettingsCommand::Update { .. }) => {
            Err(crate::error::CliError::not_sent_here())
        }
    }
}

async fn get<S: Section>(
    title: &'static str,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    let value = settings::Get::<S>::call(client, ()).await?;
    Ok(Outcome::detail(move |format, out| {
        render(title, &value, format, out)
    }))
}

async fn update<S: Section>(
    title: &'static str,
    config: S::Resource,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    let value = settings::Update::<S>::call(client, config).await?;
    Ok(Outcome::detail(move |format, out| {
        render(title, &value, format, out)
    }))
}

/// Renders a config resource: JSON as Sonarr sent it, CSV as one column per
/// field, and a table as a `DetailView` card.
fn render<T: Serialize>(
    title: &str,
    value: &T,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    let fields = match serde_json::to_value(value)? {
        serde_json::Value::Object(fields) => fields,
        serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_)
        | serde_json::Value::Array(_) => serde_json::Map::new(),
    };
    output::emit(
        &ConfigView {
            title,
            value,
            fields,
        },
        output,
        None,
        out,
    )
}

/// Renders a config singleton's JSON object as a `DetailView` card: the `id`
/// becomes an `id N` title-line badge (matching the other `get` cards); the
/// remaining keys become humanized (`humanize_enum`) `label`/`scalar`-value
/// rows, with empty/null values skipped. `title` names the config area
/// (e.g. "Naming"). Table mode only.
fn render_config_detail(
    title: &str,
    map: &serde_json::Map<String, serde_json::Value>,
    color: bool,
) -> String {
    let mut view = DetailView::new(title);
    let mut fields: Vec<(String, String)> = Vec::new();
    for (key, val) in map {
        if key == "id" {
            let id = output::card_value(val);
            if !id.is_empty() {
                view.badge(format!("id {id}"));
            }
            continue;
        }
        push_field(
            &mut fields,
            &format::humanize_enum(key),
            output::card_value(val),
        );
    }
    view.fields(None, fields);
    view.render(color)
}

/// A field's CSV column name: `ID` for the id, as every other CSV names it.
fn column(key: &str) -> String {
    if key == "id" {
        "ID".to_owned()
    } else {
        format::humanize_enum(key)
    }
}

struct ConfigView<'a, T> {
    title: &'a str,
    value: &'a T,
    fields: serde_json::Map<String, serde_json::Value>,
}
impl<T: Serialize> output::Render for ConfigView<'_, T> {
    type Data = T;
    fn data(&self) -> &T {
        self.value
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        self.fields.keys().map(|key| column(key).into()).collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        if self.fields.is_empty() {
            return Vec::new();
        }
        vec![self.fields.values().map(output::csv_value).collect()]
    }
    fn detail(&self, color: bool) -> crate::error::Result<Option<String>> {
        Ok(Some(render_config_detail(self.title, &self.fields, color)))
    }
}

#[cfg(test)]
mod tests {
    use super::{column, render_config_detail};

    #[test]
    fn naming_examples_sends_only_the_flags_given() {
        let cli = crate::cli::Cli::try_parse_from([
            "sonarr",
            "settings",
            "naming-examples",
            "--id",
            "1",
            "--rename-episodes",
            "false",
            "--standard-episode-format",
            "{Series Title} - {episode:00}",
        ])
        .expect("parse settings naming-examples");
        let crate::cli::Command::Settings {
            command: super::SettingsCommand::NamingExamples(args),
        } = cli.command
        else {
            panic!("expected `settings naming-examples`");
        };
        let query = args.query();
        assert_eq!(query.id, Some(1));
        assert_eq!(query.rename_episodes, Some(false));
        assert_eq!(
            query.standard_episode_format.as_deref(),
            Some("{Series Title} - {episode:00}")
        );
        assert_eq!(query.replace_illegal_characters, None);
        assert_eq!(query.daily_episode_format, None);
        assert_eq!(query.resource_name, None);
    }

    /// Builds a small config-shaped JSON object for card tests.
    fn sample_map() -> serde_json::Map<String, serde_json::Value> {
        let value = serde_json::json!({
            "renameEpisodes": true,
            "createEmptyFolders": false,
            "recycleBin": "",
            "minimumFreeSpace": 0,
            "standardEpisodeFormat": "{Series Title}",
            "id": 1,
        });
        match value {
            serde_json::Value::Object(map) => map,
            serde_json::Value::Null
            | serde_json::Value::Bool(_)
            | serde_json::Value::Number(_)
            | serde_json::Value::String(_)
            | serde_json::Value::Array(_) => serde_json::Map::new(),
        }
    }

    #[test]
    fn card_has_title_id_badge_humanized_labels_and_values() {
        let out = render_config_detail("Naming", &sample_map(), false);
        // Title line leads with the area name.
        assert!(out.starts_with("Naming"), "title leads the card:\n{out}");
        // id is a title-line badge, not a field.
        assert!(out.contains("id 1"), "id badge present:\n{out}");
        assert!(!out.contains("Id "), "id is not a field row:\n{out}");
        // Humanized labels (camelCase -> Title Case).
        assert!(out.contains("Rename Episodes"), "humanized label:\n{out}");
        assert!(
            out.contains("Create Empty Folders"),
            "humanized label:\n{out}"
        );
        assert!(
            out.contains("Standard Episode Format"),
            "humanized label:\n{out}"
        );
        // Values rendered via scalar.
        assert!(out.contains("{Series Title}"), "string value:\n{out}");
        // Bool false and numeric 0 are non-empty -> still shown.
        // Bool false renders as the humanized No in the table card.
        assert!(out.contains("No"), "bool false renders as No:\n{out}");
        assert!(
            !out.contains("false"),
            "raw bool spelling not in card:\n{out}"
        );
        assert!(
            out.contains("Minimum Free Space"),
            "zero label shown:\n{out}"
        );
    }

    #[test]
    fn card_skips_empty_values() {
        let out = render_config_detail("Naming", &sample_map(), false);
        // recycleBin is an empty string -> its label must not appear.
        assert!(!out.contains("Recycle Bin"), "empty value skipped:\n{out}");
    }

    #[test]
    fn card_color_toggles_ansi() {
        assert!(!render_config_detail("Naming", &sample_map(), false).contains('\u{1b}'));
        assert!(render_config_detail("Naming", &sample_map(), true).contains('\u{1b}'));
    }

    #[test]
    fn every_section_can_be_read_and_replaced() {
        let cli = crate::cli::Cli::command();
        for verb in ["get", "update"] {
            let areas: Vec<&str> = cli
                .find_subcommand("settings")
                .and_then(|settings| settings.find_subcommand(verb))
                .expect("settings verb present")
                .get_subcommands()
                .map(clap::Command::get_name)
                .collect();
            assert_eq!(
                areas,
                [
                    "naming",
                    "media-management",
                    "indexer",
                    "download-client",
                    "import-list"
                ],
                "{verb}"
            );
        }
    }

    #[test]
    fn config_has_no_server_side_commands() {
        assert!(crate::cli::Cli::try_parse_from(["sonarr", "config", "naming", "get"]).is_err());
    }

    #[test]
    fn columns_are_humanized_and_the_id_is_upper_case() {
        assert_eq!(column("id"), "ID");
        assert_eq!(column("renameEpisodes"), "Rename Episodes");
    }
}
