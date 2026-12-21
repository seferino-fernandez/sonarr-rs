//! `sonarr episode-files`: inspect, edit and delete episode files.

use std::io::Read;
use std::slice;

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::episode_files;
use sonarr_core::SonarrClient;
use sonarr_core::client::EpisodeFileQuery;
use sonarr_core::models::EpisodeFileResource;

use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flat, opt};
use crate::utils::input::read_json;

/// `episode-files` subcommands.
#[derive(Subcommand)]
pub(crate) enum EpisodeFileCommand {
    /// List episode files by series or episode file ids.
    ///
    /// Sonarr needs `--series-id` or `--episode-file-id`; without either it
    /// returns an error.
    List {
        /// Series id.
        #[arg(long)]
        series_id: Option<sonarr_core::models::SeriesId>,
        /// Episode file id to fetch (repeatable).
        #[arg(long,
            action = clap::ArgAction::Append)]
        episode_file_id: Vec<sonarr_core::models::EpisodeFileId>,
    },
    /// Show a single episode file by id.
    Get {
        /// Episode file id.
        id: sonarr_core::models::EpisodeFileId,
    },
    /// Update one episode file from a JSON document.
    ///
    /// Edit the JSON object from `sonarr --output json episode-files get <ID>`
    /// and pass it directly to `update`. Sonarr writes `quality` always
    /// (so omitting it clears the quality), `releaseGroup` when it is
    /// non-null, and `sceneName` when it is a scene title. It ignores
    /// `languages`, `indexerFlags` and `releaseType`; use `bulk-edit` for
    /// those.
    Update {
        /// Path to the episode-file JSON object, or `-` for stdin.
        source: String,
    },
    /// Update several episode files from a JSON array.
    ///
    /// Sonarr applies only the fields present in each element (`languages`,
    /// `quality`, `releaseGroup`, `indexerFlags`, `releaseType`, and
    /// `sceneName` when it is a scene title), so a sparse
    /// `[{"id": 1, "releaseGroup": "NTb"}]` is valid. The returned
    /// `customFormats`, `customFormatScore` and `qualityCutoffNotMet` are
    /// computed against the first file's series; re-`get` files of other
    /// series for accurate values.
    BulkEdit {
        /// Path to the JSON array of episode files, or `-` for stdin.
        source: String,
    },
    /// Delete an episode file from disk.
    Delete {
        /// Episode file id.
        id: sonarr_core::models::EpisodeFileId,
    },
    /// Delete several episode files from disk.
    ///
    /// Files from several series are deleted with one request per series.
    BulkDelete {
        /// Episode file ids to delete (comma-delimited).
        #[arg(long, required = true, value_delimiter = ',')]
        ids: Vec<sonarr_core::models::EpisodeFileId>,
    },
}

/// An `episode-files` subcommand with its JSON input already read and parsed.
pub(crate) enum Request<'a> {
    /// `episode-files update`.
    Update(Box<EpisodeFileResource>),
    /// `episode-files bulk-edit`.
    BulkEdit(Vec<EpisodeFileResource>),
    /// A subcommand that reads no JSON input.
    Other(&'a EpisodeFileCommand),
}

/// Reads and parses an `episode-files` subcommand's JSON input, from `stdin`
/// when its source is `-`. Runs before configuration is read, so malformed
/// `SOURCE` JSON fails without touching config or Sonarr.
pub(crate) fn prepare<'a>(
    command: &'a EpisodeFileCommand,
    stdin: &mut dyn Read,
) -> crate::error::Result<Request<'a>> {
    Ok(match command {
        EpisodeFileCommand::Update { source } => {
            Request::Update(read_json(source, "episode file JSON", stdin)?)
        }
        EpisodeFileCommand::BulkEdit { source } => {
            Request::BulkEdit(read_json(source, "episode files JSON array", stdin)?)
        }
        other @ (EpisodeFileCommand::List { .. }
        | EpisodeFileCommand::Get { .. }
        | EpisodeFileCommand::Delete { .. }
        | EpisodeFileCommand::BulkDelete { .. }) => Request::Other(other),
    })
}

/// Sends a prepared `episode-files` request and returns its result.
pub(crate) async fn run<'a>(
    request: Request<'a>,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'a>> {
    match request {
        Request::Update(file) => {
            let updated = episode_files::Update::call(client, *file).await?;
            Ok(Outcome::detail(move |format, out| {
                output::emit(&file_object(&updated), format, None, out)
            }))
        }
        Request::BulkEdit(files) => {
            let updated = episode_files::BulkUpdate::call(client, files).await?;
            Ok(Outcome::list(move |format, out| {
                render(&updated, format, out)
            }))
        }
        Request::Other(command) => run_command(command, client).await,
    }
}

/// Runs an `episode-files` subcommand that reads no JSON input.
async fn run_command<'a>(
    command: &'a EpisodeFileCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'a>> {
    Ok(match command {
        EpisodeFileCommand::List {
            series_id,
            episode_file_id,
        } => {
            let query = EpisodeFileQuery {
                series_id: *series_id,
                episode_file_ids: episode_file_id.clone(),
            };
            let files = episode_files::List::call(client, query).await?;
            Outcome::list(move |format, out| render(&files, format, out))
        }
        EpisodeFileCommand::Get { id } => {
            let file = episode_files::Get::call(client, *id).await?;
            Outcome::detail(move |format, out| output::emit(&file_object(&file), format, None, out))
        }
        EpisodeFileCommand::Delete { id } => {
            episode_files::Delete::call(client, *id).await?;
            Outcome::Receipt(Receipt::with_ids("delete", "Episode File", &[*id]))
        }
        EpisodeFileCommand::BulkDelete { ids } => {
            episode_files::BulkDelete::call(client, ids.clone()).await?;
            Outcome::Receipt(Receipt::with_ids("bulk-delete", "Episode File", ids))
        }
        // Read in [`prepare`] and sent by [`run`].
        EpisodeFileCommand::Update { .. } | EpisodeFileCommand::BulkEdit { .. } => {
            return Err(crate::error::CliError::not_sent_here());
        }
    })
}

fn render(
    files: &[EpisodeFileResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&EpisodefileView { files }, output, None, out)
}

fn file_object(file: &EpisodeFileResource) -> impl output::Render {
    output::Object {
        value: file,
        view: EpisodefileView {
            files: slice::from_ref(file),
        },
    }
}

struct EpisodefileView<'a> {
    files: &'a [EpisodeFileResource],
}
impl output::Render for EpisodefileView<'_> {
    type Data = [EpisodeFileResource];
    fn data(&self) -> &Self::Data {
        self.files
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["ID", "Season", "RelativePath", "Size", "ReleaseGroup"];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        let files = self.files;

        let rows: Vec<Vec<String>> = files
            .iter()
            .map(|f| {
                vec![
                    opt(f.id.as_ref()),
                    opt(f.season_number.as_ref()),
                    flat(f.relative_path.as_ref()),
                    opt(f.size.as_ref()),
                    flat(f.release_group.as_ref()),
                ]
            })
            .collect();
        rows
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No episode files for this series.")
    }
}

#[cfg(test)]
mod tests {
    use super::EpisodeFileCommand;

    #[test]
    fn series_id_parses_and_no_alias_is_accepted() {
        assert!(
            crate::cli::Cli::try_parse_from(["sonarr", "episode-files", "list", "--series", "5"])
                .is_err()
        );
        let cli = crate::cli::Cli::try_parse_from([
            "sonarr",
            "episode-files",
            "list",
            "--series-id",
            "5",
        ])
        .expect("parse episode-files list");
        let crate::cli::Command::EpisodeFiles {
            command: EpisodeFileCommand::List { series_id, .. },
        } = cli.command
        else {
            panic!("expected `episodefile list`");
        };
        assert_eq!(series_id, Some(crate::utils::test_ids::id(5)));
    }

    #[test]
    fn bulk_delete_parses_comma_delimited_ids_and_rejects_missing_or_zero() {
        let cli = crate::cli::Cli::try_parse_from([
            "sonarr",
            "episode-files",
            "bulk-delete",
            "--ids",
            "3,1,2",
        ])
        .expect("parse episode-files bulk-delete");
        let crate::cli::Command::EpisodeFiles {
            command: EpisodeFileCommand::BulkDelete { ids },
        } = cli.command
        else {
            panic!("expected `episode-files bulk-delete`");
        };
        assert_eq!(ids, crate::utils::test_ids::ids([3, 1, 2]));

        for args in [
            &["sonarr", "episode-files", "bulk-delete"][..],
            &["sonarr", "episode-files", "bulk-delete", "--ids", "3,0"][..],
            &["sonarr", "episode-files", "bulk-delete", "--ids", "-1"][..],
        ] {
            assert!(crate::cli::Cli::try_parse_from(args).is_err(), "{args:?}");
        }
    }
}
