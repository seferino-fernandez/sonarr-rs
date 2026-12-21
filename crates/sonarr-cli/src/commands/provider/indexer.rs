//! Indexer command data.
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
use sonarr_core::client::providers::Indexer;
use sonarr_core::models::{ApplyTags, IndexerBulkResource};
use sonarr_core::requests::{Ids, ProviderBulkEdit, TagEdit};

provider_command!(
    IndexerCommand, Indexer,
    [
        " `indexer` subcommands."
    ],
    [
        " List configured indexers."
    ],
    [
        " Show one indexer by id (secret fields redacted)."
    ], " Indexer id.",
    [
        " List available indexer implementations; filter for one full template."
    ],
    [
        " Create an indexer from a JSON file (or `-` for stdin).",
        "",
        " Build the JSON from `sonarr indexers schema --implementation <X> --output json`",
        " and fill in the real secret values: a field still holding `********` is",
        " rejected before any request."
    ],
    [
        " Replace an indexer from JSON (must include its id); file or `-` for stdin.",
        "",
        " Edit the output of `sonarr indexers get --id <ID> --output json` and leave",
        " `********` in place to keep the stored secret."
    ],
    bulk BulkEditArgs, " Apply the same settings to several indexers.",
        " Delete several indexers by id.",
        " Indexer ids to delete (comma-delimited).",
    [
        " Test an existing indexer's configuration by id."
    ],
    [
        " Test every configured indexer."
    ],
    [
        " Delete an indexer by id."]
);

/// Arguments for a bulk indexer edit.
#[derive(Args)]
#[command(group(
    ArgGroup::new("edit")
        .required(true)
        .multiple(true)
        .args([
            "enable_rss",
            "enable_automatic_search",
            "enable_interactive_search",
            "priority",
            "tags",
            "apply_tags",
        ])
))]
pub(crate) struct BulkEditArgs {
    /// Indexer ids to edit (comma-delimited).
    #[arg(long, required = true, value_delimiter = ',')]
    pub ids: Vec<sonarr_core::models::IndexerId>,
    /// Set whether the indexers are used for RSS sync.
    #[arg(long)]
    pub enable_rss: Option<bool>,
    /// Set whether the indexers are used for automatic search.
    #[arg(long)]
    pub enable_automatic_search: Option<bool>,
    /// Set whether the indexers are used for interactive search.
    #[arg(long)]
    pub enable_interactive_search: Option<bool>,
    /// Set the indexer priority.
    #[arg(long)]
    pub priority: Option<i32>,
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

impl BulkArgs<Indexer> for BulkEditArgs {
    fn to_request(&self) -> sonarr_core::Result<ProviderBulkEdit<Indexer>> {
        let args = self;
        ProviderBulkEdit::new(
            Ids::new("ids", args.ids.clone())?,
            TagEdit::new(
                (!args.tags.is_empty()).then(|| args.tags.clone()),
                args.apply_tags.clone(),
            )?,
            IndexerBulkResource {
                enable_rss: args.enable_rss,
                enable_automatic_search: args.enable_automatic_search,
                enable_interactive_search: args.enable_interactive_search,
                priority: args.priority,
                ..IndexerBulkResource::default()
            },
        )
    }
}

impl CliBulkProvider for Indexer {
    type Args = BulkEditArgs;
}

impl CliProvider for Indexer {
    provider_data!(
        BulkRequest<'a, Self>,
        "indexer",
        "Indexer",
        "indexer",
        "No indexers configured."
    );
    const SUMMARY_HEADERS: &'static [&'static str] = &[
        "ID",
        "Name",
        "Implementation",
        "Protocol",
        "Priority",
        "Enabled (RSS)",
    ];
    const SCHEMA_HEADERS: &'static [&'static str] =
        &["Implementation", "Config Contract", "Protocol"];
    fn summary_row(i: &Self::Resource, mode: OutputFormat) -> Vec<String> {
        vec![
            opt(i.id.as_ref()),
            flat(i.name.as_ref()),
            flat(i.implementation.as_ref()),
            i.protocol
                .as_ref()
                .map_or_default(|p| format::humanize_enum(&p.to_string())),
            opt(i.priority.as_ref()),
            flag(i.enable_rss.as_ref(), mode.is_table()),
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
    fn decorate(i: &Self::Resource, view: &mut DetailView) {
        if let Some(protocol) = i.protocol.as_ref() {
            view.badge(format::humanize_enum(&protocol.to_string()));
        }
        match i.enable_rss {
            Some(true) => {
                view.badge("RSS Enabled");
            }
            Some(false) => {
                view.badge("RSS Disabled");
            }
            None => {}
        }

        let mut fields: Vec<(String, String)> = Vec::new();
        push_field(&mut fields, "Priority", opt(i.priority.as_ref()));
        if !fields.is_empty() {
            view.fields(None, fields);
        }
    }
}

#[cfg(test)]
mod tests {
    use sonarr_core::models::IndexerResource;

    fn render_indexer_detail(value: &IndexerResource, color: bool) -> String {
        crate::commands::provider::render::render_detail::<Indexer>(value, color)
    }

    use super::*;
    use sonarr_core::models::{DownloadProtocol, Field};

    fn sample() -> IndexerResource {
        IndexerResource {
            id: Some(crate::utils::test_ids::id(3)),
            name: Some("Nzbgeek".to_string()),
            implementation: Some("Newznab".to_string()),
            protocol: Some(DownloadProtocol::Usenet),
            priority: Some(25),
            enable_rss: Some(true),
            fields: Some(vec![Field {
                order: Some(1),
                name: Some("apiUrl".to_string()),
                label: Some("API URL".to_string()),
                value: Some(serde_json::json!("https://api.nzbgeek.info")),
                ..Field::default()
            }]),
            ..Default::default()
        }
    }

    #[test]
    fn detail_shows_title_badges_priority_and_fields() {
        let out = render_indexer_detail(&sample(), false);
        assert!(out.starts_with("Nzbgeek"), "name is the title: {out}");
        assert!(out.contains("id 3"));
        assert!(out.contains("Newznab"));
        assert!(out.contains("Usenet"));
        assert!(out.contains("RSS Enabled"));
        assert!(out.contains("Priority"));
        assert!(out.contains("25"));
        assert!(out.contains("Fields"));
        assert!(out.contains("API URL"));
        assert!(out.contains("https://api.nzbgeek.info"));
    }

    #[test]
    fn detail_omits_fields_heading_when_no_fields() {
        let mut i = sample();
        i.fields = Some(vec![]);
        let out = render_indexer_detail(&i, false);
        assert!(!out.contains("Fields"), "no Fields heading: {out}");
    }

    #[test]
    fn detail_marks_rss_disabled() {
        let mut i = sample();
        i.enable_rss = Some(false);
        let out = render_indexer_detail(&i, false);
        assert!(out.contains("RSS Disabled"));
    }

    #[test]
    fn detail_falls_back_to_indexer_id_when_name_empty() {
        let mut i = sample();
        i.name = None;
        let out = render_indexer_detail(&i, false);
        assert!(out.starts_with("indexer 3"), "id fallback title: {out}");
    }

    #[test]
    fn detail_color_toggles_ansi() {
        assert!(render_indexer_detail(&sample(), true).contains('\u{1b}'));
        assert!(!render_indexer_detail(&sample(), false).contains('\u{1b}'));
    }
}
