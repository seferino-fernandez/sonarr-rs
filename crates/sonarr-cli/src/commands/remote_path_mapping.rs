//! `sonarr remote-path-mappings`: manage download-client remote path mappings.

use std::slice;

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::remote_path_mappings;
use sonarr_core::SonarrClient;
use sonarr_core::models::RemotePathMappingResource;

use crate::output::detail::{DetailView, push_field};
use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flat, opt};

/// `remote-path-mappings` subcommands.
#[derive(Subcommand)]
pub(crate) enum RemotePathMappingCommand {
    /// List remote path mappings.
    List,
    /// Show one mapping by id.
    Get {
        /// Mapping id.
        id: sonarr_core::models::RemotePathMappingId,
    },
    /// Add a remote path mapping.
    Create {
        /// Download-client host this mapping applies to.
        #[arg(long)]
        host: String,
        /// Path as the download client reports it.
        #[arg(long)]
        remote_path: String,
        /// Equivalent path local to Sonarr.
        #[arg(long)]
        local_path: String,
    },
    /// Replace a remote path mapping (all three paths are required).
    Update {
        /// Mapping id.
        id: sonarr_core::models::RemotePathMappingId,
        /// Download-client host this mapping applies to.
        #[arg(long)]
        host: String,
        /// Path as the download client reports it.
        #[arg(long)]
        remote_path: String,
        /// Equivalent path local to Sonarr.
        #[arg(long)]
        local_path: String,
    },
    /// Delete a remote path mapping.
    Delete {
        /// Mapping id.
        id: sonarr_core::models::RemotePathMappingId,
    },
}

/// Runs a `remote-path-mappings` subcommand.
pub(crate) async fn run(
    command: &RemotePathMappingCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match command {
        RemotePathMappingCommand::List => {
            let mappings = remote_path_mappings::List::call(client, ()).await?;
            Outcome::list(move |format, out| render(&mappings, format, out))
        }
        RemotePathMappingCommand::Get { id } => {
            let mapping = remote_path_mappings::Get::call(client, *id).await?;
            Outcome::detail(move |format, out| render_get(&mapping, format, out))
        }
        RemotePathMappingCommand::Create {
            host,
            remote_path,
            local_path,
        } => {
            let mapping = RemotePathMappingResource {
                host: Some(host.clone()),
                remote_path: Some(remote_path.clone()),
                local_path: Some(local_path.clone()),
                ..Default::default()
            };
            let created = remote_path_mappings::Create::call(client, mapping).await?;
            Outcome::detail(move |format, out| {
                output::emit(&mapping_object(&created), format, None, out)
            })
        }
        RemotePathMappingCommand::Update {
            id,
            host,
            remote_path,
            local_path,
        } => {
            let mapping = RemotePathMappingResource {
                id: Some(*id),
                host: Some(host.clone()),
                remote_path: Some(remote_path.clone()),
                local_path: Some(local_path.clone()),
                ..Default::default()
            };
            let updated = remote_path_mappings::Update::call(client, mapping).await?;
            Outcome::detail(move |format, out| {
                output::emit(&mapping_object(&updated), format, None, out)
            })
        }
        RemotePathMappingCommand::Delete { id } => {
            remote_path_mappings::Delete::call(client, *id).await?;
            Outcome::Receipt(Receipt::with_ids("delete", "Remote Path Mapping", &[*id]))
        }
    })
}

fn render(
    mappings: &[RemotePathMappingResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&RemotePathMappingView { mappings }, output, None, out)
}

fn mapping_object(mapping: &RemotePathMappingResource) -> impl output::Render {
    output::Object {
        value: mapping,
        view: RemotePathMappingView {
            mappings: slice::from_ref(mapping),
        },
    }
}

fn rows(mappings: &[RemotePathMappingResource]) -> Vec<Vec<String>> {
    mappings
        .iter()
        .map(|m| {
            vec![
                opt(m.id.as_ref()),
                flat(m.host.as_ref()),
                flat(m.remote_path.as_ref()),
                flat(m.local_path.as_ref()),
            ]
        })
        .collect()
}

/// Renders a single mapping as a JSON object, a CSV row or a table detail card.
fn render_get(
    mapping: &RemotePathMappingResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(
        &output::Detail {
            list: mapping_object(mapping),
            card: |color| render_remote_path_mapping_detail(mapping, color),
        },
        output,
        None,
        out,
    )
}

/// Renders the `remote-path-mappings get` detail card.
fn render_remote_path_mapping_detail(m: &RemotePathMappingResource, color: bool) -> String {
    let title = {
        let host = flat(m.host.as_ref());
        if host.is_empty() {
            m.id.map_or_default(|n| format!("remote path mapping {n}"))
        } else {
            host
        }
    };
    let mut view = DetailView::new(title);
    if let Some(id) = m.id {
        view.badge(format!("id {id}"));
    }

    let mut fields: Vec<(String, String)> = Vec::new();
    push_field(&mut fields, "Remote Path", flat(m.remote_path.as_ref()));
    push_field(&mut fields, "Local Path", flat(m.local_path.as_ref()));
    if !fields.is_empty() {
        view.fields(None, fields);
    }

    view.render(color)
}

struct RemotePathMappingView<'a> {
    mappings: &'a [RemotePathMappingResource],
}
impl output::Render for RemotePathMappingView<'_> {
    type Data = [RemotePathMappingResource];
    fn data(&self) -> &Self::Data {
        self.mappings
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["ID", "Host", "Remote Path", "Local Path"];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        let mappings = self.mappings;

        rows(mappings)
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No remote path mappings configured.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> RemotePathMappingResource {
        RemotePathMappingResource {
            id: Some(crate::utils::test_ids::id(2)),
            host: Some("sabnzbd".to_string()),
            remote_path: Some("/downloads/complete/".to_string()),
            local_path: Some("/data/usenet/complete/".to_string()),
            ..Default::default()
        }
    }

    #[test]
    fn rows_list_host_and_both_paths() {
        assert_eq!(
            rows(&[sample()])[0],
            [
                "2",
                "sabnzbd",
                "/downloads/complete/",
                "/data/usenet/complete/"
            ]
        );
    }

    #[test]
    fn detail_shows_host_title_badge_and_paths() {
        let out = render_remote_path_mapping_detail(&sample(), false);
        assert!(out.starts_with("sabnzbd"), "host is the title: {out}");
        assert!(out.contains("id 2"));
        assert!(out.contains("Remote Path"));
        assert!(out.contains("/downloads/complete/"));
        assert!(out.contains("Local Path"));
        assert!(out.contains("/data/usenet/complete/"));
    }

    #[test]
    fn detail_falls_back_to_mapping_id_when_host_empty() {
        let mut m = sample();
        m.host = None;
        let out = render_remote_path_mapping_detail(&m, false);
        assert!(
            out.starts_with("remote path mapping 2"),
            "id fallback title: {out}"
        );
    }

    #[test]
    fn detail_color_toggles_ansi() {
        assert!(render_remote_path_mapping_detail(&sample(), true).contains('\u{1b}'));
        assert!(!render_remote_path_mapping_detail(&sample(), false).contains('\u{1b}'));
    }
}
