//! `sonarr manual-import`: manual import of files Sonarr could not import
//! automatically. `manual-import list` shows the candidates, `reprocess`
//! re-evaluates edited items without importing them, and `commit` queues
//! Sonarr's `ManualImport` command.
//!
//! The reprocess and commit subcommands read a JSON array from a file path (or
//! `-` for stdin) in [`prepare`], before configuration is read or any request
//! is sent, so malformed JSON fails fast.

use std::io::Read;

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::manual_import;
use sonarr_core::SonarrClient;
use sonarr_core::client::ManualImportQuery;
use sonarr_core::models::{
    EpisodeResource, ImportMode, ImportRejectionResource, Language, ManualImportFile,
    ManualImportReprocessResource, ManualImportResource, QualityModel,
};

use crate::output::{self, Outcome, OutputFormat, flat, opt};
use crate::utils::input::read_json;
use crate::utils::queued::queue;

/// `manual-import` actions.
#[derive(Subcommand)]
pub(crate) enum ManualCommand {
    /// List manual-import candidate files for a folder or download.
    List {
        /// Folder to scan for importable files.
        #[arg(long)]
        folder: Option<String>,
        /// Download-client download id to scope candidates to.
        #[arg(long)]
        download_id: Option<String>,
        /// Series id to scope candidates to. With a series id, Sonarr ignores
        /// `--folder` and `--download-id`.
        #[arg(long)]
        series_id: Option<sonarr_core::models::SeriesId>,
        /// Season number to scope a series' candidates to.
        #[arg(long)]
        season: Option<i32>,
        /// Whether to filter out files already imported (Sonarr defaults to
        /// `true`).
        #[arg(long)]
        filter_existing_files: Option<bool>,
    },
    /// Re-evaluate edited manual-import items and print them with Sonarr's
    /// updated matches and rejections. Imports nothing.
    Reprocess {
        /// Path to a JSON array of items from `list` or `reprocess`, or `-` for
        /// stdin.
        source: String,
    },
    /// Queue Sonarr's `ManualImport` command for a JSON array of items. The
    /// import runs in the background; follow it with `commands get <id>`.
    Commit {
        /// Path to a JSON array of items from `list` or `reprocess`, or `-` for
        /// stdin. Each needs a `path`, a series id (`seriesId`, else
        /// `series.id`) and episode ids (`episodeIds`, else the ids of
        /// `episodes`).
        #[arg(long, value_name = "PATH")]
        file: String,
        /// How to transfer the files: `move` relocates them out of the source
        /// folder.
        #[arg(long, value_enum)]
        import_mode: ImportMode,
    },
}

/// A `manual-import` subcommand with its input already read and mapped, ready to
/// send.
pub(crate) enum Request {
    /// `manual-import list`.
    List(ManualImportQuery),
    /// `manual-import reprocess`.
    Reprocess(Vec<ManualImportReprocessResource>),
    /// `manual-import commit`.
    Commit {
        /// The files to import.
        files: Vec<ManualImportFile>,
        /// How to transfer them.
        import_mode: ImportMode,
    },
}

/// Reads and maps a `manual-import` subcommand's input, from `stdin` when its source
/// is `-`. Runs before configuration is read, so malformed input JSON fails
/// without touching config or Sonarr.
pub(crate) fn prepare(
    command: &ManualCommand,
    stdin: &mut dyn Read,
) -> crate::error::Result<Request> {
    Ok(match command {
        ManualCommand::List {
            folder,
            download_id,
            series_id,
            season,
            filter_existing_files,
        } => Request::List(ManualImportQuery {
            folder: folder.clone(),
            download_id: download_id.clone(),
            series_id: *series_id,
            season_number: *season,
            filter_existing_files: *filter_existing_files,
        }),
        ManualCommand::Reprocess { source } => {
            Request::Reprocess(read_json(source, "manual-import items JSON", stdin)?)
        }
        ManualCommand::Commit { file, import_mode } => {
            let items: Vec<serde_json::Value> = read_json(file, "manual-import items JSON", stdin)?;
            let files = sonarr_core::requests::manual_import_files(items)?;
            Request::Commit {
                files,
                import_mode: import_mode.clone(),
            }
        }
    })
}

/// Sends a prepared `manual-import` request and returns its result.
pub(crate) async fn run(
    request: Request,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match request {
        Request::List(query) => {
            let items = manual_import::List::call(client, query).await?;
            Outcome::list(move |format, out| render_candidates(&items, format, out))
        }
        Request::Reprocess(items) => {
            let items = manual_import::Reprocess::call(client, items).await?;
            Outcome::list(move |format, out| render_reprocessed(&items, format, out))
        }
        Request::Commit { files, import_mode } => {
            queue::<manual_import::Commit>(client, (files, import_mode)).await?
        }
    })
}

/// Renders manual-import candidates: each file with the series, episodes,
/// quality, languages and release group Sonarr detected, and why it would be
/// rejected.
fn render_candidates(
    items: &[ManualImportResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&RenderCandidatesView { items }, output, None, out)
}

/// Renders reprocessed items like the candidate list. A reprocessed item
/// carries its series id rather than the series object.
fn render_reprocessed(
    items: &[ManualImportReprocessResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&RenderReprocessedView { items }, output, None, out)
}

/// Lists an item's episodes as `S01E01, S01E02`.
fn episode_labels(episodes: Option<&Vec<EpisodeResource>>) -> String {
    episodes.map_or_default(|episodes| {
        episodes
            .iter()
            .map(|e| {
                format!(
                    "S{:02}E{:02}",
                    e.season_number.unwrap_or(0),
                    e.episode_number.unwrap_or(0),
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    })
}

/// The name of an item's quality, empty when absent.
fn quality_name(quality: Option<&QualityModel>) -> String {
    quality
        .and_then(|q| q.quality.as_ref())
        .map_or_default(|q| flat(q.name.as_ref()))
}

/// Lists an item's language names, comma-separated.
fn language_names(languages: Option<&Vec<Language>>) -> String {
    languages.map_or_default(|languages| {
        languages
            .iter()
            .map(|language| flat(language.name.as_ref()))
            .collect::<Vec<_>>()
            .join(", ")
    })
}

/// Lists an item's rejection reasons, `; `-separated; empty when it has none.
fn rejection_reasons(rejections: Option<&Vec<ImportRejectionResource>>) -> String {
    rejections.map_or_default(|rejections| {
        rejections
            .iter()
            .map(|rejection| flat(rejection.reason.as_ref()))
            .collect::<Vec<_>>()
            .join("; ")
    })
}

struct RenderCandidatesView<'a> {
    items: &'a [ManualImportResource],
}
impl output::Render for RenderCandidatesView<'_> {
    type Data = [ManualImportResource];
    fn data(&self) -> &Self::Data {
        self.items
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = [
            "ID",
            "Path",
            "Series",
            "Episodes",
            "Quality",
            "Languages",
            "Release Group",
            "Rejections",
        ];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        let items = self.items;

        let rows: Vec<Vec<String>> = items
            .iter()
            .map(|m| {
                vec![
                    opt(m.id.as_ref()),
                    flat(m.path.as_ref()),
                    m.series
                        .as_ref()
                        .map_or_default(|series| flat(series.title.as_ref())),
                    episode_labels(m.episodes.as_ref()),
                    quality_name(m.quality.as_ref()),
                    language_names(m.languages.as_ref()),
                    flat(m.release_group.as_ref()),
                    rejection_reasons(m.rejections.as_ref()),
                ]
            })
            .collect();

        rows
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No manual-import items.")
    }
}

struct RenderReprocessedView<'a> {
    items: &'a [ManualImportReprocessResource],
}
impl output::Render for RenderReprocessedView<'_> {
    type Data = [ManualImportReprocessResource];
    fn data(&self) -> &Self::Data {
        self.items
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = [
            "ID",
            "Path",
            "Series ID",
            "Episodes",
            "Quality",
            "Languages",
            "Release Group",
            "Rejections",
        ];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        let items = self.items;

        let rows: Vec<Vec<String>> = items
            .iter()
            .map(|m| {
                vec![
                    opt(m.id.as_ref()),
                    flat(m.path.as_ref()),
                    opt(m.series_id.as_ref()),
                    episode_labels(m.episodes.as_ref()),
                    quality_name(m.quality.as_ref()),
                    language_names(m.languages.as_ref()),
                    flat(m.release_group.as_ref()),
                    rejection_reasons(m.rejections.as_ref()),
                ]
            })
            .collect();

        rows
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No manual-import items.")
    }
}

#[cfg(test)]
mod tests {
    use super::{ManualCommand, Request, prepare};

    fn parse(args: &[&str]) -> Result<crate::cli::Cli, clap::Error> {
        crate::cli::Cli::try_parse_from(std::iter::once("sonarr").chain(args.iter().copied()))
    }

    #[test]
    fn list_passes_every_filter_through() {
        let cli = parse(&[
            "manual-import",
            "list",
            "--folder",
            "/downloads/Show",
            "--download-id",
            "abc",
            "--series-id",
            "12",
            "--season",
            "0",
            "--filter-existing-files",
            "false",
        ])
        .expect("parse manual-import list");
        let crate::cli::Command::ManualImport { command } = cli.command else {
            panic!("expected `manual-import`");
        };
        let Ok(Request::List(query)) = prepare(&command, &mut std::io::empty()) else {
            panic!("expected a list request");
        };
        assert_eq!(query.folder.as_deref(), Some("/downloads/Show"));
        assert_eq!(query.download_id.as_deref(), Some("abc"));
        assert_eq!(query.series_id, Some(crate::utils::test_ids::id(12)));
        assert_eq!(query.season_number, Some(0));
        assert_eq!(query.filter_existing_files, Some(false));
    }

    #[test]
    fn list_without_flags_leaves_every_filter_unset() {
        let cli = parse(&["manual-import", "list"]).expect("parse manual-import list");
        let crate::cli::Command::ManualImport { command } = cli.command else {
            panic!("expected `manual-import`");
        };
        assert!(matches!(command, ManualCommand::List { .. }));
        let Ok(Request::List(query)) = prepare(&command, &mut std::io::empty()) else {
            panic!("expected a list request");
        };
        assert!(query.folder.is_none());
        assert!(query.download_id.is_none());
        assert!(query.series_id.is_none());
        assert!(query.season_number.is_none());
        assert!(query.filter_existing_files.is_none());
    }

    #[test]
    fn list_rejects_a_zero_series_id() {
        assert!(parse(&["manual-import", "list", "--series-id", "0"]).is_err());
    }

    #[test]
    fn commit_rejects_an_unknown_import_mode() {
        assert!(
            parse(&[
                "manual-import",
                "commit",
                "--file",
                "-",
                "--import-mode",
                "hardlink"
            ])
            .is_err()
        );
    }

    #[test]
    fn commit_requires_file() {
        let err = parse(&["manual-import", "commit", "--import-mode", "move"])
            .err()
            .expect("missing file");
        assert_eq!(err.kind(), clap::error::ErrorKind::MissingRequiredArgument);
        assert!(err.to_string().contains("--file <PATH>"));
    }

    #[test]
    fn commit_rejects_positional_file() {
        let err = parse(&[
            "manual-import",
            "commit",
            "items.json",
            "--import-mode",
            "move",
        ])
        .err()
        .expect("unexpected positional file");
        assert_eq!(err.kind(), clap::error::ErrorKind::UnknownArgument);
    }
}
