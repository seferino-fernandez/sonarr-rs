//! `sonarr backups`: list, delete and restore backups.

use std::path::{Path, PathBuf};

use clap::{ArgGroup, Subcommand};
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::backups::{self, RestoreSource};
use sonarr_core::SonarrClient;

use super::system::render_flag_response;
use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flat, format, opt};

/// Printed to stderr after a restore, so stdout stays parseable.
const RESTART_HINT: &str =
    "Sonarr loads the restored backup on its next restart; run `sonarr system restart`.";

/// `backups` actions.
#[derive(Subcommand)]
pub(crate) enum BackupCommand {
    /// List available backups.
    List,
    /// Delete one backup.
    Delete {
        /// Backup id.
        id: sonarr_core::models::BackupId,
    },
    /// Restore a backup by id, or from an archive file with `--file`. Sonarr
    /// does not restart itself: run `sonarr system restart` afterwards.
    #[command(group(ArgGroup::new("target").required(true).args(["id", "file"])))]
    Restore {
        /// Id of an existing backup (see `sonarr backups list`).
        id: Option<sonarr_core::models::BackupId>,
        /// Backup archive to upload (`.zip`, `.db` or `.xml`; Sonarr checks
        /// the extension).
        #[arg(long, value_name = "PATH")]
        file: Option<PathBuf>,
    },
}

/// A backup action with any archive already opened.
pub(crate) enum Request {
    /// List available backups.
    List,
    /// Delete a backup by id.
    Delete(sonarr_core::models::BackupId),
    /// Restore a backup by id.
    Restore(sonarr_core::models::BackupId),
    /// Restore an archive by file name and its opened file.
    Upload(String, std::fs::File),
}

/// Opens any restore archive before configuration is read.
pub(crate) fn prepare(command: &BackupCommand) -> crate::error::Result<Request> {
    Ok(match command {
        BackupCommand::List => Request::List,
        BackupCommand::Delete { id } => Request::Delete(*id),
        BackupCommand::Restore { id: Some(id), .. } => Request::Restore(*id),
        BackupCommand::Restore {
            id: None,
            file: Some(file),
        } => {
            let (file_name, archive) = read_archive(file)?;
            Request::Upload(file_name, archive)
        }
        // Unreachable: the `target` arg group makes clap require one.
        BackupCommand::Restore {
            id: None,
            file: None,
        } => {
            return Err(crate::error::CliError::Usage(
                "give a backup id or --file".to_owned(),
            ));
        }
    })
}

/// Runs a prepared `backups` action.
pub(crate) async fn run(
    request: Request,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    let source = match request {
        Request::List => {
            let backups = backups::List::call(client, ()).await?;
            return Ok(Outcome::list(move |format, out| {
                render(&backups, format, out)
            }));
        }
        Request::Delete(id) => {
            backups::Delete::call(client, id).await?;
            return Ok(Outcome::Receipt(Receipt::with_ids(
                "delete",
                "Backup",
                &[id],
            )));
        }
        Request::Restore(id) => RestoreSource::Backup(id),
        Request::Upload(file_name, archive) => RestoreSource::Upload { file_name, archive },
    };
    let response = backups::Restore::call(client, source).await?;
    Ok(Outcome::detail(move |format, out| {
        render_flag_response(
            &response,
            "Restart Required",
            response.restart_required,
            format,
            out,
        )
    })
    .noted(RESTART_HINT))
}

/// The action to run: the given subcommand, or `list` for bare `sonarr backups`.
/// Opens the archive at `path`, returning its file name (Sonarr checks the
/// extension) and the file, which is streamed when the request is sent.
fn read_archive(path: &Path) -> crate::error::Result<(String, std::fs::File)> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            crate::error::CliError::Usage(format!(
                "backup archive path '{}' has no file name",
                path.display()
            ))
        })?
        .to_string();
    let archive = std::fs::File::open(path).map_err(|error| {
        crate::error::CliError::input(format!("backup archive '{}'", path.display()), error)
    })?;
    Ok((file_name, archive))
}

fn render(
    backups: &[sonarr_core::models::BackupResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&BackupView { backups }, output, None, out)
}

struct BackupView<'a> {
    backups: &'a [sonarr_core::models::BackupResource],
}
impl output::Render for BackupView<'_> {
    type Data = [sonarr_core::models::BackupResource];
    fn data(&self) -> &Self::Data {
        self.backups
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["ID", "Name", "Path", "Size", "Time"];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let backups = self.backups;
        backups
            .iter()
            .map(|b| {
                let (size, time) = if mode.is_table() {
                    (
                        format::bytes_opt(b.size.as_ref()),
                        format::datetime_opt(b.time.as_ref()),
                    )
                } else {
                    (opt(b.size.as_ref()), format::rfc3339_opt(b.time.as_ref()))
                };
                vec![
                    opt(b.id.as_ref()),
                    flat(b.name.as_ref()),
                    flat(b.path.as_ref()),
                    size,
                    time,
                ]
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No backups.")
    }
}

#[cfg(test)]
mod tests {
    use super::BackupCommand;
    use crate::commands::system::flag_rows;
    use sonarr_core::models::{BackupResource, BackupRestoreResource};
    use std::path::PathBuf;

    fn rows(backups: &[BackupResource], mode: crate::output::OutputFormat) -> Vec<Vec<String>> {
        crate::output::Render::rows(&super::BackupView { backups }, mode)
    }

    /// Parses `args` and returns the `backups` action they select.
    fn parsed_action(args: &[&str]) -> BackupCommand {
        let cli = crate::cli::Cli::try_parse_from(args).expect("backups command parses");
        let crate::cli::Command::Backups { command } = cli.command else {
            panic!("expected a backups command");
        };
        match command {
            BackupCommand::List => BackupCommand::List,
            BackupCommand::Delete { id } => BackupCommand::Delete { id },
            BackupCommand::Restore { id, file } => BackupCommand::Restore { id, file },
        }
    }

    #[test]
    fn backups_needs_a_subcommand() {
        assert!(crate::cli::Cli::try_parse_from(["sonarr", "backups"]).is_err());
        assert!(matches!(
            parsed_action(&["sonarr", "backups", "list"]),
            BackupCommand::List
        ));
    }

    #[test]
    fn restore_takes_an_id_or_a_file() {
        assert!(matches!(
            parsed_action(&["sonarr", "backups", "restore", "7"]),
            BackupCommand::Restore {
                id,
                file: None
            } if id.is_some_and(|id| id.get() == 7)
        ));
        let BackupCommand::Restore { id, file } = parsed_action(&[
            "sonarr",
            "backups",
            "restore",
            "--file",
            "/backups/sonarr_backup.zip",
        ]) else {
            panic!("expected `backups restore`");
        };
        assert_eq!(id, None);
        assert_eq!(file, Some(PathBuf::from("/backups/sonarr_backup.zip")));
    }

    #[test]
    fn restore_rejects_both_or_neither_target_and_a_zero_id() {
        for args in [
            &["sonarr", "backups", "restore"][..],
            &["sonarr", "backups", "restore", "7", "--file", "b.zip"][..],
            &["sonarr", "backups", "restore", "0"][..],
            &["sonarr", "backups", "delete", "0"][..],
        ] {
            assert!(crate::cli::Cli::try_parse_from(args).is_err(), "{args:?}");
        }
    }

    fn restored() -> BackupRestoreResource {
        BackupRestoreResource {
            restart_required: Some(true),
            ..BackupRestoreResource::default()
        }
    }

    #[test]
    fn restore_receipt_json_is_sonarrs_object() {
        assert_eq!(
            serde_json::to_value(restored()).unwrap(),
            serde_json::json!({"restartRequired": true})
        );
    }

    #[test]
    fn restore_receipt_table_row_is_yes() {
        assert_eq!(
            flag_rows(
                restored().restart_required,
                crate::output::OutputFormat::Table
            ),
            vec![vec!["Yes".to_string()]]
        );
        assert_eq!(
            flag_rows(Some(false), crate::output::OutputFormat::Table),
            vec![vec!["No".to_string()]]
        );
    }

    #[test]
    fn restore_receipt_csv_row_is_true() {
        assert_eq!(
            flag_rows(
                restored().restart_required,
                crate::output::OutputFormat::Csv
            ),
            vec![vec!["true".to_string()]]
        );
    }

    fn item() -> BackupResource {
        BackupResource {
            id: Some(crate::utils::test_ids::id(1)),
            size: Some(540),
            time: Some("2026-01-14T04:29:53Z".parse::<jiff::Timestamp>().unwrap()),
            ..Default::default()
        }
    }

    #[test]
    fn raw_for_csv() {
        let built = rows(&[item()], crate::output::OutputFormat::Csv);
        assert_eq!(built[0][3], "540");
        assert_eq!(built[0][4], "2026-01-14T04:29:53Z");
    }

    #[test]
    fn humanized_for_table() {
        let built = rows(&[item()], crate::output::OutputFormat::Table);
        assert_eq!(built[0][3], "540 B");
        assert_eq!(built[0][4].len(), 16);
    }
}
