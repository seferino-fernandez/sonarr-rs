//! `sonarr root-folders`: manage root folders.

use std::slice;

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::root_folders;
use sonarr_core::SonarrClient;
use sonarr_core::models::RootFolderResource;

use crate::output::detail::{DetailView, push_field};
use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flag, flat, format, opt};

/// `root-folders` subcommands.
#[derive(Subcommand)]
pub(crate) enum RootFolderCommand {
    /// List configured root folders.
    List,
    /// Show a single root folder by id.
    Get {
        /// Root folder id.
        id: sonarr_core::models::RootFolderId,
    },
    /// Register a new root folder.
    Create {
        /// Absolute path on the Sonarr host.
        path: String,
    },
    /// Remove a root folder.
    Delete {
        /// Root folder id.
        id: sonarr_core::models::RootFolderId,
    },
}

/// Runs a `root-folders` subcommand.
pub(crate) async fn run(
    command: &RootFolderCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match command {
        RootFolderCommand::List => {
            let folders = root_folders::List::call(client, ()).await?;
            Outcome::list(move |format, out| render(&folders, format, out))
        }
        RootFolderCommand::Get { id } => {
            let folder = root_folders::Get::call(client, *id).await?;
            Outcome::detail(move |format, out| render_get(&folder, format, out))
        }
        RootFolderCommand::Create { path } => {
            let folder = root_folders::Create::call(
                client,
                RootFolderResource {
                    path: Some(path.clone()),
                    ..RootFolderResource::default()
                },
            )
            .await?;
            Outcome::detail(move |format, out| {
                output::emit(&folder_object(&folder), format, None, out)
            })
        }
        RootFolderCommand::Delete { id } => {
            root_folders::Delete::call(client, *id).await?;
            Outcome::Receipt(Receipt::with_ids("delete", "Root Folder", &[*id]))
        }
    })
}

fn render(
    folders: &[RootFolderResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&RootfolderView { folders }, output, None, out)
}

fn folder_object(folder: &RootFolderResource) -> impl output::Render {
    output::Object {
        value: folder,
        view: RootfolderView {
            folders: slice::from_ref(folder),
        },
    }
}

/// Builds display rows via `Render::rows`: IEC free-space bytes in table
/// mode, raw decimal bytes in CSV (preserves the scripting contract).
/// Renders the `root-folders get` detail card.
fn render_rootfolder_detail(f: &RootFolderResource, color: bool) -> String {
    let title = {
        let path = flat(f.path.as_ref());
        if path.is_empty() {
            f.id.map_or_default(|n| format!("root folder {n}"))
        } else {
            path
        }
    };
    let mut view = DetailView::new(title);
    if let Some(id) = f.id {
        view.badge(format!("id {id}"));
    }
    match f.accessible {
        Some(true) => {
            view.badge("Accessible");
        }
        Some(false) => {
            view.badge("Inaccessible");
        }
        None => {}
    }

    let mut fields: Vec<(String, String)> = Vec::new();
    push_field(
        &mut fields,
        "Free Space",
        format::bytes_opt(f.free_space.as_ref()),
    );
    if !fields.is_empty() {
        view.fields(None, fields);
    }

    if let Some(folders) = f.unmapped_folders.as_ref()
        && !folders.is_empty()
    {
        let table_rows: Vec<Vec<String>> = folders
            .iter()
            .map(|u| vec![flat(u.name.as_ref()), flat(u.relative_path.as_ref())])
            .collect();
        view.table(
            Some("Unmapped Folders"),
            &["Name", "Relative Path"],
            table_rows,
            None,
        );
    }

    view.render(color)
}

/// Renders a single root folder as a JSON object, a CSV row or a table detail card.
fn render_get(
    folder: &RootFolderResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(
        &output::Detail {
            list: folder_object(folder),
            card: |color| render_rootfolder_detail(folder, color),
        },
        output,
        None,
        out,
    )
}

struct RootfolderView<'a> {
    folders: &'a [RootFolderResource],
}
impl output::Render for RootfolderView<'_> {
    type Data = [RootFolderResource];
    fn data(&self) -> &Self::Data {
        self.folders
    }
    fn headers(&self, mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = [
            "ID",
            "Path",
            "Accessible",
            if mode.is_table() {
                "Free Space"
            } else {
                "FreeSpace"
            },
        ];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let folders = self.folders;
        folders
            .iter()
            .map(|f| {
                let free = if mode.is_table() {
                    format::bytes_opt(f.free_space.as_ref())
                } else {
                    f.free_space.map_or_default(|b| b.to_string())
                };
                vec![
                    opt(f.id.as_ref()),
                    flat(f.path.as_ref()),
                    flag(f.accessible.as_ref(), mode.is_table()),
                    free,
                ]
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No root folders configured.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonarr_core::models::UnmappedFolder;

    fn rows(folders: &[RootFolderResource], mode: OutputFormat) -> Vec<Vec<String>> {
        output::Render::rows(&RootfolderView { folders }, mode)
    }

    #[test]
    fn detail_shows_path_title_badges_and_free_space() {
        let f = RootFolderResource {
            id: Some(crate::utils::test_ids::id(1)),
            path: Some("/data/media/tv".to_string()),
            accessible: Some(true),
            free_space: Some(12_561_165_582_336),
            ..Default::default()
        };
        let out = render_rootfolder_detail(&f, false);
        assert!(
            out.starts_with("/data/media/tv"),
            "path is the title: {out}"
        );
        assert!(out.contains("id 1"));
        assert!(out.contains("Accessible"));
        assert!(out.contains("Free Space"));
        assert!(out.contains("TiB"), "free space humanized: {out}");
    }

    #[test]
    fn detail_renders_unmapped_folders_table() {
        let f = RootFolderResource {
            id: Some(crate::utils::test_ids::id(1)),
            path: Some("/data".to_string()),
            accessible: Some(true),
            free_space: Some(100),
            unmapped_folders: Some(vec![UnmappedFolder {
                name: Some("Old Stuff".to_string()),
                path: Some("/data/Old Stuff".to_string()),
                relative_path: Some("Old Stuff".to_string()),
                extra: sonarr_core::models::UnknownFields::default(),
            }]),
            total_space: None,
            extra: sonarr_core::models::UnknownFields::default(),
        };
        let out = render_rootfolder_detail(&f, false);
        assert!(out.contains("Unmapped Folders"));
        assert!(out.contains("Old Stuff"));
    }

    #[test]
    fn detail_omits_unmapped_table_when_empty_and_marks_inaccessible() {
        let f = RootFolderResource {
            id: Some(crate::utils::test_ids::id(2)),
            path: Some("/data".to_string()),
            accessible: Some(false),
            free_space: None,
            unmapped_folders: Some(vec![]),
            total_space: None,
            extra: sonarr_core::models::UnknownFields::default(),
        };
        let out = render_rootfolder_detail(&f, false);
        assert!(
            !out.contains("Unmapped Folders"),
            "empty table omitted: {out}"
        );
        assert!(out.contains("Inaccessible"));
    }

    #[test]
    fn detail_color_toggles_ansi() {
        let f = RootFolderResource {
            id: Some(crate::utils::test_ids::id(1)),
            path: Some("/d".to_string()),
            accessible: Some(true),
            free_space: Some(100),
            ..Default::default()
        };
        assert!(render_rootfolder_detail(&f, true).contains('\u{1b}'));
        assert!(!render_rootfolder_detail(&f, false).contains('\u{1b}'));
    }

    #[test]
    fn rows_humanize_free_space() {
        let folder = RootFolderResource {
            id: Some(crate::utils::test_ids::id(5)),
            path: Some("/data/media/tv".to_string()),
            accessible: Some(true),
            free_space: Some(12_561_165_582_336),
            ..Default::default()
        };
        let built = rows(&[folder], OutputFormat::Table);
        assert_eq!(built[0][0], "5");
        assert_eq!(built[0][1], "/data/media/tv");
        assert_eq!(built[0][2], "Yes");
        assert!(
            built[0][3].ends_with("TiB"),
            "free space humanized: {}",
            built[0][3]
        );
    }

    #[test]
    fn rows_raw_free_space_for_csv() {
        let folder = RootFolderResource {
            id: Some(crate::utils::test_ids::id(5)),
            path: Some("/data/media/tv".to_string()),
            accessible: Some(true),
            free_space: Some(12_561_165_582_336),
            ..Default::default()
        };
        let built = rows(&[folder], OutputFormat::Csv);
        assert_eq!(built[0][3], "12561165582336");
    }
}
