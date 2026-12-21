//! Import list command data.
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
use sonarr_core::client::providers::ImportList;
use sonarr_core::models::{ApplyTags, ImportListBulkResource};
use sonarr_core::requests::{Ids, ProviderBulkEdit, TagEdit};

provider_command!(
    ImportListCommand, ImportList,
    [
        " `import-list` subcommands."
    ],
    [
        " List configured import lists (secret fields redacted)."
    ],
    [
        " Show one import list by id (secret fields redacted)."
    ], " Import list id.",
    [
        " List available import-list implementations; filter for one full template."
    ],
    [
        " Create an import list from a JSON file (or `-` for stdin).",
        "",
        " Build the JSON from",
        " `sonarr import-lists schema --implementation <X> --output json` and fill in",
        " the real secret values: a field still holding `********` is rejected",
        " before any request."
    ],
    [
        " Replace an import list from JSON (must include its id); file or `-` for stdin.",
        "",
        " Edit the output of `sonarr import-lists get <ID> --output json` and leave",
        " `********` in place to keep the stored secret."
    ],
    bulk BulkEditArgs, " Apply the same settings to several import lists.",
        " Delete several import lists by id.",
        " Import list ids to delete (comma-delimited).",
    [
        " Test an existing import list's configuration by id."
    ],
    [
        " Test every configured import list."
    ],
    [
        " Delete an import list by id."]
);

/// Arguments for a bulk import-list edit.
#[derive(Args)]
#[command(group(
    ArgGroup::new("edit")
        .required(true)
        .multiple(true)
        .args([
            "enable_automatic_add",
            "root_folder_path",
            "quality_profile_id",
            "tags",
            "apply_tags",
        ])
))]
pub(crate) struct BulkEditArgs {
    /// Import list ids to edit (comma-delimited).
    #[arg(long, required = true, value_delimiter = ',')]
    pub ids: Vec<sonarr_core::models::ImportListId>,
    /// Set whether series from the lists are added automatically.
    #[arg(long)]
    pub enable_automatic_add: Option<bool>,
    /// Set the root folder path for added series.
    #[arg(long)]
    pub root_folder_path: Option<String>,
    /// Set the quality profile id for added series.
    #[arg(long)]
    pub quality_profile_id: Option<sonarr_core::models::QualityProfileId>,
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

impl BulkArgs<ImportList> for BulkEditArgs {
    fn to_request(&self) -> sonarr_core::Result<ProviderBulkEdit<ImportList>> {
        let args = self;
        ProviderBulkEdit::new(
            Ids::new("ids", args.ids.clone())?,
            TagEdit::new(
                (!args.tags.is_empty()).then(|| args.tags.clone()),
                args.apply_tags.clone(),
            )?,
            ImportListBulkResource {
                enable_automatic_add: args.enable_automatic_add,
                root_folder_path: args.root_folder_path.clone(),
                quality_profile_id: args.quality_profile_id,
                ..ImportListBulkResource::default()
            },
        )
    }
}

impl CliBulkProvider for ImportList {
    type Args = BulkEditArgs;
}

impl CliProvider for ImportList {
    provider_data!(
        BulkRequest<'a, Self>,
        "import-list",
        "Import List",
        "import list",
        "No import lists configured."
    );
    const SUMMARY_HEADERS: &'static [&'static str] = &[
        "ID",
        "Name",
        "Implementation",
        "Auto Add",
        "Monitor",
        "Quality Profile",
    ];
    const SCHEMA_HEADERS: &'static [&'static str] =
        &["Implementation", "Config Contract", "List Type"];
    fn summary_row(l: &Self::Resource, mode: OutputFormat) -> Vec<String> {
        vec![
            opt(l.id.as_ref()),
            flat(l.name.as_ref()),
            flat(l.implementation.as_ref()),
            flag(l.enable_automatic_add.as_ref(), mode.is_table()),
            enum_label(l.should_monitor.as_ref(), mode),
            opt(l.quality_profile_id.as_ref()),
        ]
    }
    fn schema_row(t: &Self::Resource, mode: OutputFormat) -> Vec<String> {
        vec![
            flat(t.implementation.as_ref()),
            flat(t.config_contract.as_ref()),
            enum_label(t.list_type.as_ref(), mode),
        ]
    }
    fn decorate(l: &Self::Resource, view: &mut DetailView) {
        let mut fields: Vec<(String, String)> = Vec::new();
        push_field(
            &mut fields,
            "Auto Add",
            flag(l.enable_automatic_add.as_ref(), true),
        );
        push_field(
            &mut fields,
            "Monitor",
            enum_label(l.should_monitor.as_ref(), OutputFormat::Table),
        );
        push_field(
            &mut fields,
            "Root Folder",
            flat(l.root_folder_path.as_ref()),
        );
        push_field(
            &mut fields,
            "Quality Profile",
            opt(l.quality_profile_id.as_ref()),
        );
        if !fields.is_empty() {
            view.fields(None, fields);
        }
    }
}

fn enum_label<T: std::fmt::Display>(value: Option<&T>, mode: OutputFormat) -> String {
    value.map_or_default(|v| {
        if mode.is_table() {
            format::humanize_enum(&v.to_string())
        } else {
            v.to_string()
        }
    })
}

#[cfg(test)]
mod tests {
    use sonarr_core::models::ImportListResource;

    fn render_import_list_detail(value: &ImportListResource, color: bool) -> String {
        crate::commands::provider::render::render_detail::<ImportList>(value, color)
    }
    fn summary_rows(items: &[ImportListResource], mode: OutputFormat) -> Vec<Vec<String>> {
        items
            .iter()
            .map(|item| ImportList::summary_row(item, mode))
            .collect()
    }

    use super::*;
    use sonarr_core::models::{Field, MonitorTypes};

    fn sample() -> ImportListResource {
        ImportListResource {
            id: Some(crate::utils::test_ids::id(3)),
            name: Some("Trakt Watchlist".to_string()),
            implementation: Some("TraktUserImport".to_string()),
            enable_automatic_add: Some(true),
            should_monitor: Some(MonitorTypes::FirstSeason),
            root_folder_path: Some("/tv".to_string()),
            quality_profile_id: Some(crate::utils::test_ids::id(1)),
            fields: Some(vec![Field {
                order: Some(1),
                name: Some("authUser".to_string()),
                label: Some("Auth User".to_string()),
                value: Some(serde_json::json!("operator")),
                ..Field::default()
            }]),
            ..Default::default()
        }
    }

    #[test]
    fn summary_rows_humanize_for_table_only() {
        let table = summary_rows(&[sample()], OutputFormat::Table);
        assert_eq!(
            table[0],
            [
                "3",
                "Trakt Watchlist",
                "TraktUserImport",
                "Yes",
                "First Season",
                "1"
            ]
        );
        let csv = summary_rows(&[sample()], OutputFormat::Csv);
        assert_eq!(csv[0][3..5], ["true", "firstSeason"]);
    }

    #[test]
    fn detail_shows_title_badges_settings_and_fields() {
        let out = render_import_list_detail(&sample(), false);
        assert!(
            out.starts_with("Trakt Watchlist"),
            "name is the title: {out}"
        );
        assert!(out.contains("id 3"));
        assert!(out.contains("TraktUserImport"));
        assert!(out.contains("Auto Add"));
        assert!(out.contains("Root Folder"));
        assert!(out.contains("/tv"));
        assert!(out.contains("Fields"));
        assert!(out.contains("Auth User"));
        assert!(out.contains("operator"));
    }

    #[test]
    fn detail_falls_back_to_import_list_id_when_name_empty() {
        let mut l = sample();
        l.name = None;
        let out = render_import_list_detail(&l, false);
        assert!(out.starts_with("import list 3"), "id fallback title: {out}");
    }

    #[test]
    fn detail_omits_fields_heading_when_no_fields() {
        let mut l = sample();
        l.fields = Some(vec![]);
        let out = render_import_list_detail(&l, false);
        assert!(!out.contains("Fields"), "no Fields heading: {out}");
    }
}
