//! Download client command data.
use super::macros::{provider_command, provider_data};
use super::{
    BulkArgs, BulkRequest, CliBulkProvider, CliProvider, Input, Operation, ProviderCommand,
};
use crate::output::OutputFormat;
use crate::output::detail::DetailView;
use crate::output::detail::push_field;
use crate::output::{flag, flat, format, opt};
use clap::Subcommand;
use clap::{ArgGroup, Args};
use sonarr_core::client::providers::DownloadClient;
use sonarr_core::models::{ApplyTags, DownloadClientBulkResource};
use sonarr_core::requests::{Ids, ProviderBulkEdit, TagEdit};

provider_command!(
    DownloadClientCommand, DownloadClient,
    [
        " `download-client` subcommands."
    ],
    [
        " List configured download clients."
    ],
    [
        " Show one download client by id (secret fields redacted)."
    ], " Download client id.",
    [
        " List available download-client implementations; filter for one template."
    ],
    [
        " Create a download client from a JSON file (or `-` for stdin).",
        "",
        " Build the JSON from",
        " `sonarr download-clients schema --implementation <X> --output json` and fill in",
        " the real secret values: a field still holding `********` is rejected",
        " before any request."
    ],
    [
        " Replace a download client from JSON (must include its id); file or `-` for stdin.",
        "",
        " Edit the output of `sonarr download-clients get --id <ID> --output json` and",
        " leave `********` in place to keep the stored secret."
    ],
    bulk BulkEditArgs, " Apply the same settings to several download clients.",
        " Delete several download clients by id.",
        " Download client ids to delete (comma-delimited).",
    [
        " Test an existing download client's configuration by id."
    ],
    [
        " Test every configured download client."
    ],
    [
        " Delete a download client by id."]
);

/// Arguments for a bulk download-client edit.
#[derive(Args)]
#[command(group(
    ArgGroup::new("edit")
        .required(true)
        .multiple(true)
        .args([
            "enable",
            "priority",
            "remove_completed_downloads",
            "remove_failed_downloads",
            "tags",
            "apply_tags",
        ])
))]
pub(crate) struct BulkEditArgs {
    /// Download client ids to edit (comma-delimited).
    #[arg(long, required = true, value_delimiter = ',')]
    pub ids: Vec<sonarr_core::models::DownloadClientId>,
    /// Set whether the download clients are enabled.
    #[arg(long)]
    pub enable: Option<bool>,
    /// Set the download client priority.
    #[arg(long)]
    pub priority: Option<i32>,
    /// Set whether completed downloads are removed from the client.
    #[arg(long)]
    pub remove_completed_downloads: Option<bool>,
    /// Set whether failed downloads are removed from the client.
    #[arg(long)]
    pub remove_failed_downloads: Option<bool>,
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

impl BulkArgs<DownloadClient> for BulkEditArgs {
    fn to_request(&self) -> sonarr_core::Result<ProviderBulkEdit<DownloadClient>> {
        let args = self;
        ProviderBulkEdit::new(
            Ids::new("ids", args.ids.clone())?,
            TagEdit::new(
                (!args.tags.is_empty()).then(|| args.tags.clone()),
                args.apply_tags.clone(),
            )?,
            DownloadClientBulkResource {
                enable: args.enable,
                priority: args.priority,
                remove_completed_downloads: args.remove_completed_downloads,
                remove_failed_downloads: args.remove_failed_downloads,
                ..DownloadClientBulkResource::default()
            },
        )
    }
}

impl CliBulkProvider for DownloadClient {
    type Args = BulkEditArgs;
}

impl CliProvider for DownloadClient {
    provider_data!(
        BulkRequest<'a, Self>,
        "download-client",
        "Download Client",
        "download client",
        "No download clients configured."
    );
    const SUMMARY_HEADERS: &'static [&'static str] = &[
        "ID",
        "Name",
        "Implementation",
        "Protocol",
        "Priority",
        "Enabled",
    ];
    const SCHEMA_HEADERS: &'static [&'static str] =
        &["Implementation", "Config Contract", "Protocol"];
    fn summary_row(c: &Self::Resource, mode: OutputFormat) -> Vec<String> {
        vec![
            opt(c.id.as_ref()),
            flat(c.name.as_ref()),
            flat(c.implementation.as_ref()),
            c.protocol
                .as_ref()
                .map_or_default(|p| format::humanize_enum(&p.to_string())),
            opt(c.priority.as_ref()),
            flag(c.enable.as_ref(), mode.is_table()),
        ]
    }
    fn schema_row(t: &Self::Resource, _mode: OutputFormat) -> Vec<String> {
        vec![
            flat(t.implementation.as_ref()),
            flat(t.config_contract.as_ref()),
            t.protocol
                .as_ref()
                .map_or_default(|p| format::humanize_enum(&p.to_string())),
        ]
    }
    fn decorate(c: &Self::Resource, view: &mut DetailView) {
        if let Some(protocol) = c.protocol.as_ref() {
            view.badge(format::humanize_enum(&protocol.to_string()));
        }
        match c.enable {
            Some(true) => {
                view.badge("Enabled");
            }
            Some(false) => {
                view.badge("Disabled");
            }
            None => {}
        }

        let mut fields: Vec<(String, String)> = Vec::new();
        push_field(&mut fields, "Priority", opt(c.priority.as_ref()));
        if !fields.is_empty() {
            view.fields(None, fields);
        }
    }
}

#[cfg(test)]
mod tests {
    use sonarr_core::models::DownloadClientResource;

    fn render_download_client_detail(value: &DownloadClientResource, color: bool) -> String {
        crate::commands::provider::render::render_detail::<DownloadClient>(value, color)
    }

    use super::*;
    use sonarr_core::models::{DownloadProtocol, Field};

    fn sample() -> DownloadClientResource {
        DownloadClientResource {
            id: Some(crate::utils::test_ids::id(7)),
            name: Some("SABnzbd".to_string()),
            implementation: Some("Sabnzbd".to_string()),
            protocol: Some(DownloadProtocol::Usenet),
            priority: Some(1),
            enable: Some(true),
            fields: Some(vec![Field {
                order: Some(1),
                name: Some("host".to_string()),
                label: Some("Host".to_string()),
                value: Some(serde_json::json!("localhost")),
                ..Field::default()
            }]),
            ..Default::default()
        }
    }

    #[test]
    fn detail_shows_title_badges_priority_and_fields() {
        let out = render_download_client_detail(&sample(), false);
        assert!(out.starts_with("SABnzbd"), "name is the title: {out}");
        assert!(out.contains("id 7"));
        assert!(out.contains("Sabnzbd"));
        assert!(out.contains("Usenet"));
        assert!(out.contains("Enabled"));
        assert!(out.contains("Priority"));
        assert!(out.contains("Fields"));
        assert!(out.contains("Host"));
        assert!(out.contains("localhost"));
    }

    #[test]
    fn detail_omits_fields_heading_when_no_fields() {
        let mut c = sample();
        c.fields = Some(vec![]);
        let out = render_download_client_detail(&c, false);
        assert!(!out.contains("Fields"), "no Fields heading: {out}");
    }

    #[test]
    fn detail_marks_disabled() {
        let mut c = sample();
        c.enable = Some(false);
        let out = render_download_client_detail(&c, false);
        assert!(out.contains("Disabled"));
    }

    #[test]
    fn detail_falls_back_to_client_id_when_name_empty() {
        let mut c = sample();
        c.name = None;
        let out = render_download_client_detail(&c, false);
        assert!(
            out.starts_with("download client 7"),
            "id fallback title: {out}"
        );
    }

    #[test]
    fn detail_color_toggles_ansi() {
        assert!(render_download_client_detail(&sample(), true).contains('\u{1b}'));
        assert!(!render_download_client_detail(&sample(), false).contains('\u{1b}'));
    }
}
