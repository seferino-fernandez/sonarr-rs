//! `sonarr series`: manage the series library.

use std::io::Read;
use std::slice;

use clap::{ArgGroup, Args, Subcommand};
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::series;
use sonarr_core::SonarrClient;
#[cfg(feature = "v5")]
use sonarr_core::models::SeasonResource;
use sonarr_core::models::{
    ApplyTags, LinkedId, NewItemMonitorTypes, RenameEpisodeResource, SeasonPassResource,
    SeriesResource, SeriesTypes,
};
use sonarr_core::requests::{
    Ids, SeasonPass, SeriesBulkDelete, SeriesBulkEdit, SeriesEdits, TagEdit,
};

use crate::output::detail::{DetailView, push_field};
use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flag, flat, format, opt};
use crate::utils::filters::switch;
use crate::utils::input::read_json;

/// `series` subcommands.
#[derive(Subcommand)]
pub(crate) enum SeriesCommand {
    /// List every series in the library.
    List {
        /// Only the series with this TVDB id.
        #[arg(long)]
        tvdb_id: Option<i32>,
        /// Include season images.
        #[arg(long)]
        include_season_images: bool,
    },
    /// Show a single series by id.
    Get {
        /// Series id.
        id: sonarr_core::models::SeriesId,
        /// Include season images.
        #[arg(long)]
        include_season_images: bool,
    },
    /// Search TVDB/indexers for series to add.
    Lookup {
        /// Search term (title, `tvdbid:NNN`, `imdb:ttNNN`, ...).
        term: String,
    },
    /// Add a series found via lookup to the library.
    Add(AddArgs),
    /// Replace a series from a complete JSON object (id read from the body).
    Update {
        /// Path to a complete series JSON document, or `-` for stdin.
        source: String,
        /// Move the series' files when its path changes.
        #[arg(long)]
        move_files: bool,
    },
    /// Set whether a series is monitored.
    Monitor {
        /// Series id.
        id: sonarr_core::models::SeriesId,
        /// `true` to monitor, `false` to unmonitor.
        #[arg(action = clap::ArgAction::Set)]
        monitored: bool,
    },
    /// Set series and season monitoring across series (season pass).
    ///
    /// A `monitoringOptions.monitor` value also makes Sonarr rewrite episode
    /// monitoring for each listed series and recompute its season flags.
    SeasonPass {
        /// Path to a complete season-pass JSON document, or `-` for stdin.
        source: String,
    },
    /// Update one season's settings, such as monitoring (Sonarr v5).
    #[cfg(feature = "v5")]
    SeasonUpdate {
        /// Series id.
        series_id: sonarr_core::models::SeriesId,
        /// Path to a complete `SeasonResource` JSON document, or `-` for stdin.
        source: String,
    },
    /// Delete a series.
    Delete {
        /// Series id.
        id: sonarr_core::models::SeriesId,
        /// Also delete the series' files from disk.
        #[arg(long, action = clap::ArgAction::SetTrue)]
        delete_files: sonarr_core::models::DeleteFiles,
        /// Also exclude the series from import lists.
        #[arg(long, action = clap::ArgAction::SetTrue)]
        add_import_list_exclusion: sonarr_core::models::AddImportListExclusion,
    },
    /// Edit settings for several series at once.
    BulkEdit(BulkEditArgs),
    /// Delete several series at once.
    BulkDelete(BulkDeleteArgs),
    /// Preview the file renames Sonarr would apply to a series.
    RenamePreview {
        /// Series id.
        #[arg(long)]
        series_id: sonarr_core::models::SeriesId,
        /// Season number (0 for specials); every season when omitted.
        #[arg(long)]
        season: Option<i32>,
    },
}

/// Arguments for adding a series.
#[derive(Args)]
pub(crate) struct AddArgs {
    /// Lookup term used to resolve the series (first match is added).
    pub term: String,
    /// Quality profile id (see `sonarr quality-profiles list`).
    #[arg(long)]
    pub quality_profile_id: sonarr_core::models::QualityProfileId,
    /// Root folder path (see `sonarr root-folders list`).
    #[arg(long)]
    pub root_folder: String,
    /// Language profile id (Sonarr v3 only).
    #[arg(long)]
    pub language_profile_id: Option<sonarr_core::models::LanguageProfileId>,
    /// Monitor the series after adding.
    #[arg(long)]
    pub monitored: bool,
}

/// Arguments for a bulk series edit.
#[derive(Args)]
#[command(group(
    ArgGroup::new("edit")
        .required(true)
        .multiple(true)
        .args([
            "monitored",
            "monitor_new_items",
            "quality_profile_id",
            "series_type",
            "season_folder",
            "root_folder",
            "move_files",
            "tags",
            "apply_tags",
        ])
))]
pub(crate) struct BulkEditArgs {
    /// Series ids to edit (comma-delimited).
    #[arg(long, required = true, value_delimiter = ',')]
    pub ids: Vec<sonarr_core::models::SeriesId>,
    /// Set whether the series are monitored.
    #[arg(long)]
    pub monitored: Option<bool>,
    /// Set whether newly added episodes are monitored.
    #[arg(long)]
    pub monitor_new_items: Option<NewItemMonitorTypes>,
    /// Set the quality profile id.
    #[arg(long)]
    pub quality_profile_id: Option<sonarr_core::models::QualityProfileId>,
    /// Set the series type.
    #[arg(long)]
    pub series_type: Option<SeriesTypes>,
    /// Set whether seasons use their own folders.
    #[arg(long)]
    pub season_folder: Option<bool>,
    /// Set the root folder path.
    #[arg(long)]
    pub root_folder: Option<String>,
    /// Move existing files when changing the root folder.
    #[arg(long)]
    pub move_files: bool,
    /// Tag ids to apply (repeatable and comma-delimited).
    #[arg(long = "tag",
        value_delimiter = ',',
        action = clap::ArgAction::Append,
        requires = "apply_tags")]
    pub tags: Vec<sonarr_core::models::TagId>,
    /// How to apply the supplied tags.
    #[arg(long, requires = "tags")]
    pub apply_tags: Option<ApplyTags>,
}

/// Arguments for a bulk series deletion.
#[derive(Args)]
pub(crate) struct BulkDeleteArgs {
    /// Series ids to delete (comma-delimited).
    #[arg(long, required = true, value_delimiter = ',')]
    pub ids: Vec<sonarr_core::models::SeriesId>,
    /// Also delete the series' files from disk.
    #[arg(long, action = clap::ArgAction::SetTrue)]
    pub delete_files: sonarr_core::models::DeleteFiles,
    /// Add the series to the import list exclusion list.
    #[arg(long, action = clap::ArgAction::SetTrue)]
    pub add_import_list_exclusion: sonarr_core::models::AddImportListExclusion,
}

/// A `series` subcommand with its JSON input already read and parsed.
pub(crate) enum Request<'a> {
    /// `series update`.
    Update(Box<series::UpdateParams>),
    /// `series season-pass`.
    SeasonPass {
        /// The season-pass document to send.
        pass: SeasonPass,
        /// The series ids it targets, for the receipt.
        ids: Vec<sonarr_core::models::SeriesId>,
    },
    /// `series season-update`.
    #[cfg(feature = "v5")]
    SeasonUpdate {
        /// The series the season belongs to.
        series_id: sonarr_core::models::SeriesId,
        /// The season document to send; its `seasonNumber` is set.
        season: SeasonResource,
    },
    /// A subcommand that reads no JSON input.
    Other(&'a SeriesCommand),
}

/// Reads and parses a `series` subcommand's JSON input, from `stdin` when its
/// source is `-`. Runs before configuration is read, so malformed `SOURCE`
/// JSON fails without touching config or Sonarr.
pub(crate) fn prepare<'a>(
    command: &'a SeriesCommand,
    stdin: &mut dyn Read,
) -> crate::error::Result<Request<'a>> {
    Ok(match command {
        SeriesCommand::Update { source, move_files } => {
            let series: SeriesResource = read_json(source, "series JSON", stdin)?;
            let Some(id) = series.id else {
                return Err(crate::error::CliError::input(
                    crate::utils::input::source_name(source),
                    "series has no id; cannot target the update",
                ));
            };
            Request::Update(Box::new(series::UpdateParams {
                id,
                series,
                move_files: *move_files,
            }))
        }
        SeriesCommand::SeasonPass { source } => {
            let pass: SeasonPassResource = read_json(source, "season pass JSON", stdin)?;
            let pass = SeasonPass::new(pass)?;
            let ids = pass.series_ids().to_vec();
            Request::SeasonPass { pass, ids }
        }
        #[cfg(feature = "v5")]
        SeriesCommand::SeasonUpdate { series_id, source } => {
            let season: SeasonResource = read_json(source, "season JSON", stdin)?;
            if season.season_number.is_none() {
                return Err(crate::error::CliError::input(
                    crate::utils::input::source_name(source),
                    "season has no seasonNumber; cannot target the update",
                ));
            }
            Request::SeasonUpdate {
                series_id: *series_id,
                season,
            }
        }
        other => Request::Other(other),
    })
}

/// Sends a prepared `series` request and returns its result.
pub(crate) async fn run<'a>(
    request: Request<'a>,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'a>> {
    match request {
        Request::Update(params) => {
            let updated = series::Update::call(client, *params).await?;
            Ok(Outcome::detail(move |format, out| {
                render_one(&updated, format, out)
            }))
        }
        Request::SeasonPass { pass, ids } => {
            series::SeasonPass::call(client, pass).await?;
            Ok(Outcome::Receipt(Receipt::with_ids(
                "season-pass",
                "Series",
                &ids,
            )))
        }
        #[cfg(feature = "v5")]
        Request::SeasonUpdate { series_id, season } => {
            let updated = series::UpdateSeason::call(client, (series_id, season)).await?;
            Ok(Outcome::detail(move |format, out| {
                render_season(&updated, format, out)
            }))
        }
        Request::Other(command) => run_command(command, client).await,
    }
}

/// Runs a `series` subcommand that reads no JSON input.
async fn run_command<'a>(
    command: &'a SeriesCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'a>> {
    Ok(match command {
        SeriesCommand::List {
            tvdb_id,
            include_season_images,
        } => {
            let found = series::List::call(
                client,
                series::ListParams {
                    tvdb_id: *tvdb_id,
                    include_season_images: switch(*include_season_images),
                },
            )
            .await?;
            Outcome::list(move |format, out| render(&found, format, out))
        }
        SeriesCommand::Get {
            id,
            include_season_images,
        } => {
            let found = series::Get::call(
                client,
                series::GetParams {
                    id: *id,
                    include_season_images: switch(*include_season_images),
                },
            )
            .await?;
            Outcome::detail(move |format, out| render_one(&found, format, out))
        }
        SeriesCommand::Lookup { term } => {
            let found = series::Lookup::call(client, term.clone()).await?;
            Outcome::list(move |format, out| render(&found, format, out))
        }
        SeriesCommand::Add(args) => {
            let added = series::Add::call(client, args.to_params()).await?;
            series_row(added)
        }
        SeriesCommand::Monitor { id, monitored } => {
            let updated = series::SetMonitored::call(client, (*id, *monitored)).await?;
            series_row(updated)
        }
        SeriesCommand::Delete {
            id,
            delete_files,
            add_import_list_exclusion,
        } => {
            series::Delete::call(
                client,
                series::DeleteParams {
                    id: *id,
                    delete_files: *delete_files,
                    add_import_list_exclusion: *add_import_list_exclusion,
                },
            )
            .await?;
            Outcome::Receipt(Receipt::with_ids("delete", "Series", &[*id]))
        }
        SeriesCommand::BulkEdit(args) => {
            series::BulkEdit::call(client, args.to_request()?).await?;
            Outcome::Receipt(Receipt::with_ids("bulk-edit", "Series", &args.ids))
        }
        SeriesCommand::BulkDelete(args) => {
            series::BulkDelete::call(client, args.to_request()?).await?;
            Outcome::Receipt(Receipt::with_ids("bulk-delete", "Series", &args.ids))
        }
        SeriesCommand::RenamePreview { series_id, season } => {
            let preview = series::RenamePreview::call(client, (*series_id, *season)).await?;
            Outcome::list(move |format, out| render_rename_preview(&preview, format, out))
        }
        // Read in [`prepare`] and sent by [`run`].
        SeriesCommand::Update { .. } | SeriesCommand::SeasonPass { .. } => {
            return Err(crate::error::CliError::not_sent_here());
        }
        #[cfg(feature = "v5")]
        SeriesCommand::SeasonUpdate { .. } => {
            return Err(crate::error::CliError::not_sent_here());
        }
    })
}

impl AddArgs {
    fn to_params(&self) -> series::AddParams {
        series::AddParams {
            lookup: series::AddLookup::FirstMatch(self.term.clone()),
            quality_profile_id: self.quality_profile_id,
            root_folder: self.root_folder.clone(),
            language_profile_id: self.language_profile_id,
            monitored: self.monitored,
        }
    }
}

impl BulkEditArgs {
    fn to_request(&self) -> sonarr_core::Result<SeriesBulkEdit> {
        SeriesBulkEdit::new(
            Ids::new("ids", self.ids.clone())?,
            TagEdit::new(
                (!self.tags.is_empty()).then(|| self.tags.clone()),
                self.apply_tags.clone(),
            )?,
            SeriesEdits {
                monitored: self.monitored,
                monitor_new_items: self.monitor_new_items.clone(),
                quality_profile_id: self.quality_profile_id,
                series_type: self.series_type.clone(),
                season_folder: self.season_folder,
                root_folder_path: self.root_folder.clone(),
                move_files: self.move_files,
            },
        )
    }
}

impl BulkDeleteArgs {
    fn to_request(&self) -> sonarr_core::Result<SeriesBulkDelete> {
        Ok(SeriesBulkDelete::new(
            Ids::new("ids", self.ids.clone())?,
            self.delete_files,
            self.add_import_list_exclusion,
        ))
    }
}

fn render(
    series: &[SeriesResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&SeriesView { series }, output, None, out)
}

fn series_row(series: SeriesResource) -> Outcome<'static> {
    Outcome::detail(move |format, out| output::emit(&series_object(&series), format, None, out))
}

fn series_object(series: &SeriesResource) -> impl output::Render {
    output::Object {
        value: series,
        view: SeriesView {
            series: slice::from_ref(series),
        },
    }
}

const RENAME_PREVIEW_HEADERS: [&str; 5] = [
    "Episode File ID",
    "Season",
    "Episodes",
    "Existing Path",
    "New Path",
];

/// Table-mode line printed when the preview has nothing to rename.
const NO_RENAMES: &str = "No files to rename.";

fn render_rename_preview(
    preview: &[RenameEpisodeResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&RenderRenamePreviewView { preview }, output, None, out)
}

fn rename_preview_rows(preview: &[RenameEpisodeResource]) -> Vec<Vec<String>> {
    preview
        .iter()
        .map(|r| {
            let episodes = r.episode_numbers.as_ref().map_or_default(|numbers| {
                numbers
                    .iter()
                    .map(i32::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            });
            vec![
                opt(r.episode_file_id.as_ref()),
                opt(r.season_number.as_ref()),
                episodes,
                flat(r.existing_path.as_ref()),
                flat(r.new_path.as_ref()),
            ]
        })
        .collect()
}

/// Renders a single series as a JSON object, a CSV row or a table detail card.
fn render_one(
    series: &SeriesResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(
        &output::Detail {
            list: series_object(series),
            card: |color| render_series_detail(series, color),
        },
        output,
        None,
        out,
    )
}

/// Joins the present external ids into one line (`tvdb 282_254 · imdb tt0903747 · id 40`).
fn series_ids(s: &SeriesResource) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(t) = s.tvdb_id {
        parts.push(format!("tvdb {t}"));
    }
    if let Some(i) = s.imdb_id.as_ref() {
        parts.push(format!("imdb {i}"));
    }
    if let Some(t) = s.tmdb_id {
        parts.push(format!("tmdb {t}"));
    }
    if let Some(id) = s.id {
        parts.push(format!("id {id}"));
    }
    parts.join(" · ")
}

/// Builds the "Files" / "Size" / "Progress" cells from a statistics-like row.
fn progress_cells(files: i32, total: i32, size: Option<i64>, pct: f64) -> (String, String, String) {
    let files_cell = format!("{files}/{total}");
    let size_cell = size.map_or_default(format::bytes);
    let progress = format!("{}  {}", format::bar(pct / 100.0, 10), format::percent(pct));
    (files_cell, size_cell, progress)
}

/// One `Seasons` table row per season: number, monitored dot and progress.
fn season_rows(s: &SeriesResource) -> Vec<Vec<String>> {
    let seasons = s.seasons.as_ref();
    seasons
        .into_iter()
        .flatten()
        .map(|season| {
            let stats = season.statistics.as_ref();
            let pct = stats.and_then(|x| x.percent_of_episodes).unwrap_or(0.0);
            let (files, size, progress) = progress_cells(
                stats.and_then(|x| x.episode_file_count).unwrap_or(0),
                stats.and_then(|x| x.episode_count).unwrap_or(0),
                stats.and_then(|x| x.size_on_disk),
                pct,
            );
            let mon = if season.monitored.unwrap_or(false) {
                "●"
            } else {
                "○"
            };
            vec![
                season.season_number.unwrap_or(0).to_string(),
                mon.to_string(),
                files,
                size,
                progress,
            ]
        })
        .collect()
}

/// Renders the rich `series get` detail view.
fn render_series_detail(s: &SeriesResource, color: bool) -> String {
    let title = format!(
        "{}{}",
        flat(s.title.as_ref()),
        s.year.map_or_default(|y| format!(" ({y})")),
    );
    let mut view = DetailView::new(title);

    if let Some(status) = s.status.as_ref() {
        view.badge(format::humanize_enum(&status.to_string()));
    }
    if let Some(rating) = s.ratings.as_ref()
        && let Some(value) = rating.value
    {
        let votes = rating.votes.unwrap_or(0);
        view.badge(format!(
            "★ {value} ({} votes)",
            format::thousands(i64::from(votes))
        ));
    }

    let mut fields: Vec<(String, String)> = Vec::new();
    push_field(&mut fields, "Network", flat(s.network.as_ref()));
    if let Some(rt) = s.runtime {
        push_field(&mut fields, "Runtime", format!("{rt} min"));
    }
    let genres = s.genres.as_ref().map_or_default(|g| g.join(", "));
    push_field(&mut fields, "Genres", genres);
    push_field(&mut fields, "Cert", flat(s.certification.as_ref()));
    if let Some(monitored) = s.monitored {
        push_field(
            &mut fields,
            "Monitored",
            output::bool_label(monitored).to_string(),
        );
    }
    if let Some(q) = s.quality_profile_id.and_then(LinkedId::id) {
        push_field(&mut fields, "Quality", format!("profile {q}"));
    }
    push_field(&mut fields, "Added", format::date_opt(s.added.as_ref()));
    push_field(&mut fields, "Path", flat(s.path.as_ref()));
    push_field(&mut fields, "IDs", series_ids(s));
    if !fields.is_empty() {
        view.fields(None, fields);
    }

    let rows = season_rows(s);

    let footer = s.statistics.as_ref().map(|st| {
        let pct = st.percent_of_episodes.unwrap_or(0.0);
        let (files, size, progress) = progress_cells(
            st.episode_file_count.unwrap_or(0),
            st.total_episode_count.unwrap_or(0),
            st.size_on_disk,
            pct,
        );
        vec!["Total".to_string(), String::new(), files, size, progress]
    });

    view.table(
        Some("Seasons"),
        &["#", "Mon", "Files", "Size", "Progress"],
        rows,
        footer,
    );

    view.render(color)
}

struct SeriesView<'a> {
    series: &'a [SeriesResource],
}

impl output::Render for SeriesView<'_> {
    type Data = [SeriesResource];
    fn data(&self) -> &Self::Data {
        self.series
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["ID", "Title", "Year", "Status", "Monitored", "TVDB", "Path"];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let series = self.series;
        series
            .iter()
            .map(|s| {
                vec![
                    opt(s.id.as_ref()),
                    flat(s.title.as_ref()),
                    opt(s.year.as_ref()),
                    s.status
                        .as_ref()
                        .map_or_default(|st| format::humanize_enum(&st.to_string())),
                    flag(s.monitored.as_ref(), mode.is_table()),
                    opt(s.tvdb_id.as_ref()),
                    flat(s.path.as_ref()),
                ]
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No series in the library.")
    }
}

struct RenderRenamePreviewView<'a> {
    preview: &'a [RenameEpisodeResource],
}
impl output::Render for RenderRenamePreviewView<'_> {
    type Data = [RenameEpisodeResource];
    fn data(&self) -> &Self::Data {
        self.preview
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers: &[&str] = &RENAME_PREVIEW_HEADERS;
        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        let preview = self.preview;

        rename_preview_rows(preview)
    }
    fn empty_message(&self) -> Option<&str> {
        Some(NO_RENAMES)
    }
}

/// Renders the season `series season-update` returns: the season object as
/// JSON, one CSV row, or a short detail card in table mode.
#[cfg(feature = "v5")]
fn render_season(
    season: &SeasonResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&SeasonView { season }, output, None, out)
}

/// The `series season-update` CSV columns.
#[cfg(feature = "v5")]
const SEASON_HEADERS: [&str; 5] = ["Season", "Title", "Monitored", "Episodes", "Size On Disk"];

#[cfg(feature = "v5")]
struct SeasonView<'a> {
    season: &'a SeasonResource,
}

#[cfg(feature = "v5")]
impl SeasonView<'_> {
    /// `episodeFileCount/episodeCount`, empty unless both are present.
    fn episodes(&self) -> String {
        self.season
            .statistics
            .as_ref()
            .and_then(|s| Some(format!("{}/{}", s.episode_file_count?, s.episode_count?)))
            .unwrap_or_default()
    }

    /// The season's size on disk, empty when absent.
    fn size(&self, humanize: bool) -> String {
        let size = self.season.statistics.as_ref().and_then(|s| s.size_on_disk);
        if humanize {
            format::bytes_opt(size.as_ref())
        } else {
            opt(size.as_ref())
        }
    }
}

#[cfg(feature = "v5")]
impl output::Render for SeasonView<'_> {
    type Data = SeasonResource;
    fn data(&self) -> &Self::Data {
        self.season
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        SEASON_HEADERS
            .iter()
            .map(|header| (*header).into())
            .collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let humanize = mode.is_table();
        vec![vec![
            opt(self.season.season_number.as_ref()),
            flat(self.season.title.as_ref()),
            flag(self.season.monitored.as_ref(), humanize),
            self.episodes(),
            self.size(humanize),
        ]]
    }
    fn detail(&self, color: bool) -> crate::error::Result<Option<String>> {
        Ok(Some(self.card(color)))
    }
}

#[cfg(feature = "v5")]
impl SeasonView<'_> {
    /// The table-mode card: `Season {n}` (or `Specials`) and the season's
    /// title, then its monitoring, episode counts and size on disk.
    fn card(&self, color: bool) -> String {
        let s = self.season;
        let number = match s.season_number {
            Some(0) => "Specials".to_owned(),
            Some(n) => format!("Season {n}"),
            None => "Season".to_owned(),
        };
        let title = flat(s.title.as_ref());
        let heading = if title.is_empty() {
            number
        } else {
            format!("{number} · {title}")
        };
        let mut view = DetailView::new(heading);
        let mut fields = Vec::new();
        push_field(&mut fields, "Monitored", flag(s.monitored.as_ref(), true));
        push_field(&mut fields, "Episodes", self.episodes());
        push_field(&mut fields, "Size on disk", self.size(true));
        view.fields(None, fields);
        view.render(color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonarr_core::models::{
        Ratings, SeasonResource, SeasonStatisticsResource, SeriesStatisticsResource,
        SeriesStatusType,
    };

    fn rows(series: &[SeriesResource], mode: OutputFormat) -> Vec<Vec<String>> {
        output::Render::rows(&SeriesView { series }, mode)
    }

    #[test]
    fn series_delete_parses_add_import_list_exclusion() {
        let cli = crate::cli::Cli::try_parse_from([
            "sonarr",
            "series",
            "delete",
            "3",
            "--add-import-list-exclusion",
        ])
        .expect("parse series delete");
        let crate::cli::Command::Series {
            command:
                SeriesCommand::Delete {
                    id,
                    delete_files,
                    add_import_list_exclusion,
                },
        } = cli.command
        else {
            panic!("expected `series delete`");
        };
        assert_eq!(id, crate::utils::test_ids::id(3));
        assert_eq!(delete_files, sonarr_core::models::DeleteFiles::No);
        assert_eq!(
            add_import_list_exclusion,
            sonarr_core::models::AddImportListExclusion::Yes
        );
    }

    fn bojack() -> SeriesResource {
        SeriesResource {
            id: Some(crate::utils::test_ids::id(40)),
            title: Some("BoJack Horseman".to_string()),
            year: Some(2014),
            status: Some(SeriesStatusType::Ended),
            network: Some("Netflix".to_string()),
            runtime: Some(26),
            genres: Some(vec!["Animation".to_string(), "Comedy".to_string()]),
            certification: Some("TV-MA".to_string()),
            monitored: Some(true),
            tvdb_id: Some(282_254),
            ratings: Some(Ratings {
                votes: Some(233_888),
                value: Some(8.8),
                extra: sonarr_core::models::UnknownFields::default(),
            }),
            seasons: Some(vec![SeasonResource {
                season_number: Some(1),
                monitored: Some(true),
                statistics: Some(SeasonStatisticsResource {
                    episode_file_count: Some(12),
                    episode_count: Some(12),
                    size_on_disk: Some(60_544_109_029),
                    percent_of_episodes: Some(100.0),
                    ..Default::default()
                }),
                ..Default::default()
            }]),
            statistics: Some(SeriesStatisticsResource {
                episode_file_count: Some(76),
                total_episode_count: Some(84),
                size_on_disk: Some(187_289_930_092),
                percent_of_episodes: Some(100.0),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn rows_bool_humanized_table_raw_csv() {
        let s = SeriesResource {
            id: Some(crate::utils::test_ids::id(1)),
            title: Some("Show".to_string()),
            monitored: Some(true),
            ..Default::default()
        };
        // Table mode (humanize) -> Yes; csv mode -> raw contract.
        assert_eq!(rows(slice::from_ref(&s), OutputFormat::Table)[0][4], "Yes");
        assert_eq!(rows(slice::from_ref(&s), OutputFormat::Csv)[0][4], "true");
    }

    #[test]
    fn series_detail_renders_key_lines() {
        let out = render_series_detail(&bojack(), false);
        assert!(out.contains("BoJack Horseman (2014)"));
        assert!(out.contains("Ended"));
        assert!(out.contains("★ 8.8 (233,888 votes)"));
        assert!(out.contains("Netflix"));
        assert!(out.contains("26 min"));
        assert!(out.contains("Animation, Comedy"));
        assert!(out.contains("tvdb 282254"));
        assert!(out.contains("56.4 GiB"), "season size humanized");
        assert!(out.contains("174.4 GiB"), "series total humanized");
        assert!(out.contains("Total"));
        assert!(!out.contains('\u{1b}'), "no ANSI when color off");
    }

    #[test]
    fn series_detail_colorizes_when_enabled() {
        assert!(render_series_detail(&bojack(), true).contains('\u{1b}'));
    }

    #[test]
    fn series_detail_monitored_capitalized() {
        let s = SeriesResource {
            id: Some(crate::utils::test_ids::id(1)),
            title: Some("Show".to_string()),
            monitored: Some(true),
            ..Default::default()
        };
        let out = render_series_detail(&s, false);
        assert!(out.contains("Yes"), "monitored renders Yes:\n{out}");
    }

    #[test]
    fn series_get_rejects_zero() {
        match crate::cli::Cli::try_parse_from(["sonarr", "series", "get", "0"]) {
            Err(_) => {}
            Ok(_) => panic!("expected series get 0 to be rejected"),
        }
    }

    #[test]
    fn series_get_rejects_negative() {
        match crate::cli::Cli::try_parse_from(["sonarr", "series", "get", "-1"]) {
            Err(_) => {}
            Ok(_) => panic!("expected series get -1 to be rejected"),
        }
    }

    #[test]
    fn series_get_accepts_one() {
        let cli = crate::cli::Cli::try_parse_from(["sonarr", "series", "get", "1"])
            .expect("series get 1 parses");
        let crate::cli::Command::Series {
            command: SeriesCommand::Get { id, .. },
        } = cli.command
        else {
            panic!("expected `series get`");
        };
        assert_eq!(id, crate::utils::test_ids::id(1));
    }

    fn rename_row(
        file_id: i32,
        episodes: Vec<i32>,
        existing: &str,
        new: &str,
    ) -> RenameEpisodeResource {
        RenameEpisodeResource {
            series_id: Some(crate::utils::test_ids::linked(7)),
            season_number: Some(2),
            episode_numbers: Some(episodes),
            episode_file_id: Some(crate::utils::test_ids::linked(file_id)),
            existing_path: Some(existing.to_string()),
            new_path: Some(new.to_string()),
            ..RenameEpisodeResource::default()
        }
    }

    #[test]
    fn rename_preview_table_rows_show_file_season_episodes_and_paths() {
        let preview = [
            rename_row(
                512,
                vec![3, 4],
                "Season 02/The.Expanse.S02E03E04.720p.mkv",
                "Season 02/The Expanse - S02E03-E04 - Static + Godspeed [HDTV-720p].mkv",
            ),
            rename_row(
                513,
                vec![5],
                "Season 02/the.expanse.205.mkv",
                "Season 02/The Expanse - S02E05 - Home [WEBDL-1080p].mkv",
            ),
        ];
        assert_eq!(
            rename_preview_rows(&preview),
            vec![
                vec![
                    "512",
                    "2",
                    "3, 4",
                    "Season 02/The.Expanse.S02E03E04.720p.mkv",
                    "Season 02/The Expanse - S02E03-E04 - Static + Godspeed [HDTV-720p].mkv",
                ],
                vec![
                    "513",
                    "2",
                    "5",
                    "Season 02/the.expanse.205.mkv",
                    "Season 02/The Expanse - S02E05 - Home [WEBDL-1080p].mkv",
                ],
            ]
        );
        assert_eq!(
            RENAME_PREVIEW_HEADERS.len(),
            rename_preview_rows(&preview)[0].len()
        );
        render_rename_preview(
            &preview,
            OutputFormat::Table,
            &mut output::Out::new(&mut Vec::new(), output::TableWidth::Unlimited, false),
        )
        .expect("populated preview renders");
    }

    #[test]
    fn rename_preview_table_is_empty_when_nothing_to_rename() {
        // No rows makes the shared emitter print the empty-state line.
        assert_eq!(rename_preview_rows(&[]), [] as [Vec<String>; 0]);
        render_rename_preview(
            &[],
            OutputFormat::Table,
            &mut output::Out::new(&mut Vec::new(), output::TableWidth::Unlimited, false),
        )
        .expect("empty preview renders");
    }

    #[test]
    fn rename_preview_accepts_season_zero() {
        let cli = crate::cli::Cli::try_parse_from([
            "sonarr",
            "series",
            "rename-preview",
            "--series-id",
            "7",
            "--season",
            "0",
        ])
        .expect("season 0 (specials) must remain valid");
        let crate::cli::Command::Series {
            command: SeriesCommand::RenamePreview { series_id, season },
        } = cli.command
        else {
            panic!("expected `series rename-preview`");
        };
        assert_eq!((series_id.get(), season), (7, Some(0)));
    }

    #[test]
    fn rename_preview_rejects_zero_series_id() {
        assert!(
            crate::cli::Cli::try_parse_from([
                "sonarr",
                "series",
                "rename-preview",
                "--series-id",
                "0"
            ])
            .is_err()
        );
    }

    #[test]
    fn series_add_rejects_zero_quality_profile() {
        match crate::cli::Cli::try_parse_from([
            "sonarr",
            "series",
            "add",
            "the wire",
            "--quality-profile-id",
            "0",
            "--root-folder",
            "/tv",
        ]) {
            Err(_) => {}
            Ok(_) => panic!("expected series add with quality-profile-id 0 to be rejected"),
        }
    }

    fn parse_bulk_edit(argv: &[&str]) -> BulkEditArgs {
        let cli = crate::cli::Cli::try_parse_from(argv).expect("bulk edit parses");
        let crate::cli::Command::Series {
            command: SeriesCommand::BulkEdit(args),
        } = cli.command
        else {
            panic!("expected `series bulk-edit`");
        };
        args
    }

    #[test]
    fn bulk_edit_parses_repeated_and_comma_delimited_tags_and_typed_values() {
        let args = parse_bulk_edit(&[
            "sonarr",
            "series",
            "bulk-edit",
            "--ids",
            "1,2",
            "--monitor-new-items",
            "none",
            "--series-type",
            "anime",
            "--tag",
            "3,4",
            "--tag",
            "5",
            "--apply-tags",
            "replace",
        ]);
        assert_eq!(args.ids, crate::utils::test_ids::ids([1, 2]));
        assert_eq!(args.tags, crate::utils::test_ids::ids([3, 4, 5]));
        assert_eq!(args.monitor_new_items, Some(NewItemMonitorTypes::None));
        assert_eq!(args.series_type, Some(SeriesTypes::Anime));
        assert_eq!(args.apply_tags, Some(ApplyTags::Replace));
    }

    #[test]
    fn bulk_edit_rejects_invalid_and_noop_combinations() {
        for args in [
            vec!["sonarr", "series", "bulk-edit", "--ids", "1"],
            vec!["sonarr", "series", "bulk-edit", "--ids", "1", "--tag", "2"],
            vec![
                "sonarr",
                "series",
                "bulk-edit",
                "--ids",
                "1",
                "--apply-tags",
                "add",
            ],
            vec![
                "sonarr",
                "series",
                "bulk-edit",
                "--ids",
                "1",
                "--series-type",
                "weekly",
            ],
            vec![
                "sonarr",
                "series",
                "bulk-edit",
                "--ids",
                "1",
                "--tag",
                "0",
                "--apply-tags",
                "add",
            ],
        ] {
            assert!(crate::cli::Cli::try_parse_from(args).is_err());
        }
    }

    #[test]
    fn bulk_edit_serialization_is_exact_and_omits_unset_fields() {
        let args = parse_bulk_edit(&[
            "sonarr",
            "series",
            "bulk-edit",
            "--ids",
            "4,9",
            "--monitored",
            "false",
            "--move-files",
        ]);
        assert_eq!(
            serde_json::to_value(args.to_request().expect("valid request"))
                .expect("editor serializes"),
            serde_json::json!({
                "seriesIds": [4, 9],
                "monitored": false,
                "moveFiles": true,
            })
        );
    }

    #[test]
    fn bulk_edit_serialization_maps_every_supported_field() {
        let args = parse_bulk_edit(&[
            "sonarr",
            "series",
            "bulk-edit",
            "--ids",
            "4,9",
            "--monitor-new-items",
            "none",
            "--quality-profile-id",
            "6",
            "--series-type",
            "daily",
            "--season-folder",
            "false",
            "--root-folder",
            "/tv/new",
            "--tag",
            "2,3",
            "--apply-tags",
            "remove",
        ]);
        assert_eq!(
            serde_json::to_value(args.to_request().expect("valid request"))
                .expect("editor serializes"),
            serde_json::json!({
                "seriesIds": [4, 9],
                "monitorNewItems": "none",
                "qualityProfileId": 6,
                "seriesType": "daily",
                "seasonFolder": false,
                "rootFolderPath": "/tv/new",
                "tags": [2, 3],
                "applyTags": "remove",
            })
        );
    }

    #[test]
    fn bulk_delete_serialization_omits_bare_flags_when_absent() {
        let args = BulkDeleteArgs {
            ids: vec![crate::utils::test_ids::id(4), crate::utils::test_ids::id(9)],
            delete_files: sonarr_core::models::DeleteFiles::No,
            add_import_list_exclusion: sonarr_core::models::AddImportListExclusion::No,
        };
        assert_eq!(
            serde_json::to_value(args.to_request().expect("valid request"))
                .expect("editor serializes"),
            serde_json::json!({"seriesIds": [4, 9]})
        );

        let delete_args = BulkDeleteArgs {
            ids: vec![crate::utils::test_ids::id(4), crate::utils::test_ids::id(9)],
            delete_files: sonarr_core::models::DeleteFiles::Yes,
            add_import_list_exclusion: sonarr_core::models::AddImportListExclusion::Yes,
        };
        assert_eq!(
            serde_json::to_value(delete_args.to_request().expect("valid request"))
                .expect("editor serializes"),
            serde_json::json!({
                "seriesIds": [4, 9],
                "deleteFiles": true,
                "addImportListExclusion": true,
            })
        );
    }

    fn season_pass_from(value: serde_json::Value) -> SeasonPassResource {
        serde_json::from_value(value).expect("valid season pass JSON")
    }

    #[test]
    fn season_pass_series_ids_lists_each_series_id() {
        let pass = season_pass_from(serde_json::json!({
            "series": [
                {"id": 12, "monitored": true, "seasons": [{"seasonNumber": 0, "monitored": false}]},
                {"id": 40, "seasons": [{"seasonNumber": 2, "monitored": true}]}
            ]
        }));
        assert_eq!(
            SeasonPass::new(pass)
                .expect("valid season pass")
                .series_ids(),
            crate::utils::test_ids::ids([12, 40])
        );
    }

    #[test]
    fn season_pass_series_ids_rejects_an_empty_series_list() {
        for value in [
            serde_json::json!({}),
            serde_json::json!({"series": null}),
            serde_json::json!({"series": []}),
        ] {
            let err = SeasonPass::new(season_pass_from(value.clone()))
                .expect_err("empty series list must fail");
            assert_eq!(
                err.to_string(),
                "invalid request: season pass must list at least one series",
                "input {value}"
            );
        }
    }

    #[test]
    fn season_pass_series_ids_rejects_missing_or_non_positive_ids() {
        for value in [
            serde_json::json!({"series": [{"monitored": true}]}),
            serde_json::json!({"series": [{"id": 0}]}),
        ] {
            let err = SeasonPass::new(season_pass_from(value.clone()))
                .expect_err("bad series id must fail");
            assert_eq!(
                err.to_string(),
                "invalid request: every season pass series must have a positive id",
                "input {value}"
            );
        }
        serde_json::from_value::<SeasonPassResource>(
            serde_json::json!({"series": [{"id": 12}, {"id": -3}]}),
        )
        .expect_err("a negative series id is not an id");
    }
}
