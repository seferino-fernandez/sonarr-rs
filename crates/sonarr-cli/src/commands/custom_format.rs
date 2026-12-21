//! `sonarr custom-formats`: read and write custom formats (the scoring mechanism).
//!
//! `create`/`update` take a complete JSON object (a file path, or `-` for stdin);
//! `update` reads the id from the body. A `PUT` replaces the whole resource, so the
//! body must be complete; strict typed parsing fails fast on partial JSON.
//! `bulk-edit` sets "include custom format when renaming" on several custom
//! formats at once and prints them like `list`; `bulk-delete` deletes several
//! by id and prints a receipt.

use std::io::Read;
use std::slice;

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::custom_formats;
use sonarr_core::SonarrClient;
use sonarr_core::models::CustomFormatResource;

use crate::output::detail::{DetailView, push_field};
use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flag, flat, opt};
use crate::utils::input::read_json;

/// `custom-formats` subcommands.
#[derive(Subcommand)]
pub(crate) enum CustomFormatCommand {
    /// List all custom formats.
    List,
    /// Show a single custom format by id.
    Get {
        /// Custom format id.
        id: sonarr_core::models::CustomFormatId,
    },
    /// Show the catalog of available specification implementations (always JSON).
    Schema,
    /// Create a custom format from a complete JSON object (a file path, or `-` for stdin).
    Create {
        /// Path to a JSON custom-format object, or `-` to read stdin.
        source: String,
    },
    /// Replace a custom format from a complete JSON object (id read from the body).
    Update {
        /// Path to a JSON custom-format object, or `-` to read stdin.
        source: String,
    },
    /// Delete a custom format by id.
    Delete {
        /// Custom format id.
        id: sonarr_core::models::CustomFormatId,
    },
    /// Set "include custom format when renaming" on several custom formats.
    BulkEdit {
        /// Custom format ids to edit (comma-delimited).
        #[arg(long, required = true, value_delimiter = ',')]
        ids: Vec<sonarr_core::models::CustomFormatId>,
        /// Include the custom format in renamed file names (`true` or `false`).
        #[arg(long, required = true, action = clap::ArgAction::Set)]
        include_custom_format_when_renaming: bool,
    },
    /// Delete several custom formats by id.
    BulkDelete {
        /// Custom format ids to delete (comma-delimited).
        #[arg(long, required = true, value_delimiter = ',')]
        ids: Vec<sonarr_core::models::CustomFormatId>,
    },
}

/// A `custom-formats` subcommand with its JSON input already read and parsed.
pub(crate) enum Request<'a> {
    /// `custom-formats create`.
    Create(CustomFormatResource),
    /// `custom-formats update`.
    Update(CustomFormatResource),
    /// A subcommand that reads no JSON input.
    Other(&'a CustomFormatCommand),
}

/// Reads and parses a `custom-formats` subcommand's JSON input. Runs before
/// configuration is read, so malformed `SOURCE` JSON fails without touching
/// config or Sonarr.
pub(crate) fn prepare<'a>(
    command: &'a CustomFormatCommand,
    stdin: &mut dyn Read,
) -> crate::error::Result<Request<'a>> {
    Ok(match command {
        CustomFormatCommand::Create { source } => {
            Request::Create(read_json(source, "custom format JSON", stdin)?)
        }
        CustomFormatCommand::Update { source } => {
            Request::Update(read_json(source, "custom format JSON", stdin)?)
        }
        other @ (CustomFormatCommand::List
        | CustomFormatCommand::Get { .. }
        | CustomFormatCommand::Schema
        | CustomFormatCommand::Delete { .. }
        | CustomFormatCommand::BulkEdit { .. }
        | CustomFormatCommand::BulkDelete { .. }) => Request::Other(other),
    })
}

/// Sends a prepared `custom-formats` request.
pub(crate) async fn run<'a>(
    request: Request<'a>,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'a>> {
    match request {
        Request::Create(cf) => {
            let created = custom_formats::Create::call(client, cf).await?;
            Ok(Outcome::detail(move |format, out| {
                output::emit(&format_object(&created), format, None, out)
            }))
        }
        Request::Update(cf) => {
            let updated = custom_formats::Update::call(client, cf).await?;
            Ok(Outcome::detail(move |format, out| {
                output::emit(&format_object(&updated), format, None, out)
            }))
        }
        Request::Other(command) => run_command(command, client).await,
    }
}

/// Runs a `custom-formats` subcommand that reads no JSON input.
async fn run_command<'a>(
    command: &'a CustomFormatCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'a>> {
    Ok(match command {
        CustomFormatCommand::List => {
            let formats = custom_formats::List::call(client, ()).await?;
            Outcome::list(move |format, out| render(&formats, format, out))
        }
        CustomFormatCommand::Get { id } => {
            let cf = custom_formats::Get::call(client, *id).await?;
            Outcome::detail(move |format, out| render_get(&cf, format, out))
        }
        // The client returns an untyped value, so there are no columns to tabulate.
        CustomFormatCommand::Schema => {
            let schema = custom_formats::Schema::call(client, ()).await?;
            Outcome::detail(move |_format, out| output::write_json(&schema, out))
        }
        CustomFormatCommand::Delete { id } => {
            custom_formats::Delete::call(client, *id).await?;
            Outcome::Receipt(Receipt::with_ids("delete", "Custom Format", &[*id]))
        }
        CustomFormatCommand::BulkEdit {
            ids,
            include_custom_format_when_renaming,
        } => {
            let edit = custom_formats::IncludeWhenRenaming {
                ids: ids.clone(),
                include: *include_custom_format_when_renaming,
            };
            let formats = custom_formats::BulkEdit::call(client, edit).await?;
            Outcome::list(move |format, out| render(&formats, format, out))
        }
        CustomFormatCommand::BulkDelete { ids } => {
            custom_formats::BulkDelete::call(client, ids.clone()).await?;
            Outcome::Receipt(Receipt::with_ids("bulk-delete", "Custom Format", ids))
        }
        // Read in [`prepare`] and sent by [`run`].
        CustomFormatCommand::Create { .. } | CustomFormatCommand::Update { .. } => {
            return Err(crate::error::CliError::not_sent_here());
        }
    })
}

fn render(
    formats: &[CustomFormatResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&CustomFormatView { formats }, output, None, out)
}

fn format_object(format: &CustomFormatResource) -> impl output::Render {
    output::Object {
        value: format,
        view: CustomFormatView {
            formats: slice::from_ref(format),
        },
    }
}

fn rows(formats: &[CustomFormatResource]) -> Vec<Vec<String>> {
    formats
        .iter()
        .map(|c| {
            vec![
                opt(c.id.as_ref()),
                flat(c.name.as_ref()),
                spec_count(c).to_string(),
            ]
        })
        .collect()
}

/// The number of specifications on a custom format (0 when null/absent).
fn spec_count(cf: &CustomFormatResource) -> usize {
    cf.specifications.as_ref().map_or(0, Vec::len)
}

/// Renders a single custom format as a JSON object, a CSV row or a table detail card.
fn render_get(
    cf: &CustomFormatResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(
        &output::Detail {
            list: format_object(cf),
            card: |color| render_custom_format_detail(cf, color),
        },
        output,
        None,
        out,
    )
}

/// Renders the `custom-formats get` detail card.
fn render_custom_format_detail(cf: &CustomFormatResource, color: bool) -> String {
    let title = {
        let name = flat(cf.name.as_ref());
        if name.is_empty() {
            cf.id.map_or_default(|n| format!("custom format {n}"))
        } else {
            name
        }
    };
    let mut view = DetailView::new(title);
    if let Some(id) = cf.id {
        view.badge(format!("id {id}"));
    }

    let mut fields: Vec<(String, String)> = Vec::new();
    push_field(
        &mut fields,
        "Include When Renaming",
        flag(cf.include_custom_format_when_renaming.as_ref(), true),
    );
    if !fields.is_empty() {
        view.fields(None, fields);
    }

    if let Some(specs) = cf.specifications.as_ref()
        && !specs.is_empty()
    {
        let table_rows: Vec<Vec<String>> = specs
            .iter()
            .map(|s| {
                vec![
                    flat(s.name.as_ref()),
                    flat(s.implementation.as_ref()),
                    flag(s.negate.as_ref(), true),
                    flag(s.required.as_ref(), true),
                ]
            })
            .collect();
        view.table(
            Some("Specifications"),
            &["Name", "Implementation", "Negate", "Required"],
            table_rows,
            None,
        );
    }

    view.render(color)
}

struct CustomFormatView<'a> {
    formats: &'a [CustomFormatResource],
}
impl output::Render for CustomFormatView<'_> {
    type Data = [CustomFormatResource];
    fn data(&self) -> &Self::Data {
        self.formats
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["ID", "Name", "Specs"];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        let formats = self.formats;

        rows(formats)
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No custom formats.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonarr_core::models::CustomFormatSpecificationSchema;

    fn sample() -> CustomFormatResource {
        CustomFormatResource {
            id: Some(crate::utils::test_ids::id(12)),
            name: Some("x265".to_string()),
            include_custom_format_when_renaming: Some(true),
            specifications: Some(vec![CustomFormatSpecificationSchema {
                name: Some("HEVC".to_string()),
                implementation: Some("ReleaseTitleSpecification".to_string()),
                negate: Some(false),
                required: Some(true),
                ..Default::default()
            }]),
            ..Default::default()
        }
    }

    #[test]
    fn rows_count_specifications() {
        assert_eq!(rows(&[sample()])[0], ["12", "x265", "1"]);
        let mut cf = sample();
        cf.specifications = None;
        assert_eq!(rows(&[cf])[0][2], "0");
    }

    #[test]
    fn detail_shows_title_badge_renaming_and_specs_table() {
        let out = render_custom_format_detail(&sample(), false);
        assert!(out.starts_with("x265"), "name is the title: {out}");
        assert!(out.contains("id 12"));
        assert!(out.contains("Include When Renaming"));
        assert!(out.contains("Specifications"));
        assert!(out.contains("HEVC"));
        assert!(out.contains("ReleaseTitleSpecification"));
        assert!(out.contains("Yes"));
        assert!(out.contains("No"));
    }

    #[test]
    fn detail_omits_specs_table_when_empty() {
        let mut cf = sample();
        cf.specifications = Some(vec![]);
        let out = render_custom_format_detail(&cf, false);
        assert!(
            !out.contains("Specifications"),
            "empty table omitted: {out}"
        );
    }

    #[test]
    fn detail_falls_back_to_custom_format_id_when_name_empty() {
        let mut cf = sample();
        cf.name = None;
        let out = render_custom_format_detail(&cf, false);
        assert!(
            out.starts_with("custom format 12"),
            "id fallback title: {out}"
        );
    }

    #[test]
    fn detail_color_toggles_ansi() {
        assert!(render_custom_format_detail(&sample(), true).contains('\u{1b}'));
        assert!(!render_custom_format_detail(&sample(), false).contains('\u{1b}'));
    }
}
