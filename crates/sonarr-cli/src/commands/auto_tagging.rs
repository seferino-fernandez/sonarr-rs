//! `sonarr auto-tagging`: read and write auto-tagging rules, which apply tags
//! to series matching their specifications.
//!
//! `create`/`update` take a complete JSON object (a file path, or `-` for stdin);
//! `update` reads the id from the body. A `PUT` replaces the whole rule, so the
//! body must be complete. Edit the object from `get --output json` and pass it
//! directly to `update`. `schema` prints the specification templates to build a rule from.

use std::io::Read;
use std::slice;

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::auto_tagging;
use sonarr_core::SonarrClient;
use sonarr_core::models::AutoTaggingResource;

use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flag, flat, opt};
use crate::utils::input::read_json;

/// The table-mode line printed when there are no rules.
const NO_AUTO_TAGGING_RULES: &str = "No auto-tagging rules.";

/// `auto-tagging` subcommands.
#[derive(Subcommand)]
pub(crate) enum AutoTaggingCommand {
    /// List all auto-tagging rules.
    List,
    /// Show a single auto-tagging rule by id.
    Get {
        /// Auto-tagging rule id.
        id: sonarr_core::models::AutoTaggingId,
    },
    /// Show the catalog of available specification implementations (always JSON).
    Schema,
    /// Create an auto-tagging rule from a complete JSON object (a file path, or `-` for stdin).
    Create {
        /// Path to a JSON auto-tagging object, or `-` to read stdin.
        source: String,
    },
    /// Replace an auto-tagging rule from a complete JSON object (id read from the body).
    Update {
        /// Path to a JSON auto-tagging object, or `-` to read stdin.
        source: String,
    },
    /// Delete an auto-tagging rule by id.
    Delete {
        /// Auto-tagging rule id.
        id: sonarr_core::models::AutoTaggingId,
    },
}

/// An `auto-tagging` subcommand with its JSON input already read and parsed.
pub(crate) enum Request<'a> {
    /// `auto-tagging create`.
    Create(AutoTaggingResource),
    /// `auto-tagging update`.
    Update(AutoTaggingResource),
    /// A subcommand that reads no JSON input.
    Other(&'a AutoTaggingCommand),
}

/// Reads and parses an `auto-tagging` subcommand's JSON input. Runs before
/// configuration is read, so malformed `SOURCE` JSON fails without touching
/// config or Sonarr.
pub(crate) fn prepare<'a>(
    command: &'a AutoTaggingCommand,
    stdin: &mut dyn Read,
) -> crate::error::Result<Request<'a>> {
    Ok(match command {
        AutoTaggingCommand::Create { source } => {
            Request::Create(read_json(source, "auto tagging JSON", stdin)?)
        }
        AutoTaggingCommand::Update { source } => {
            Request::Update(read_json(source, "auto tagging JSON", stdin)?)
        }
        other @ (AutoTaggingCommand::List
        | AutoTaggingCommand::Get { .. }
        | AutoTaggingCommand::Schema
        | AutoTaggingCommand::Delete { .. }) => Request::Other(other),
    })
}

/// Sends a prepared `auto-tagging` request.
pub(crate) async fn run(
    request: Request<'_>,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    match request {
        Request::Create(resource) => {
            let created = auto_tagging::Create::call(client, resource).await?;
            Ok(Outcome::detail(move |format, out| {
                output::emit(&rule_object(&created), format, None, out)
            }))
        }
        Request::Update(resource) => {
            let updated = auto_tagging::Update::call(client, resource).await?;
            Ok(Outcome::detail(move |format, out| {
                output::emit(&rule_object(&updated), format, None, out)
            }))
        }
        Request::Other(command) => run_command(command, client).await,
    }
}

/// Runs an `auto-tagging` subcommand that reads no JSON input.
async fn run_command(
    command: &AutoTaggingCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match command {
        AutoTaggingCommand::List => {
            let rules = auto_tagging::List::call(client, ()).await?;
            Outcome::list(move |format, out| render(&rules, format, out))
        }
        AutoTaggingCommand::Get { id } => {
            let rule = auto_tagging::Get::call(client, *id).await?;
            Outcome::detail(move |format, out| output::emit(&rule_object(&rule), format, None, out))
        }
        AutoTaggingCommand::Schema => {
            let schema = auto_tagging::Schema::call(client, ()).await?;
            Outcome::detail(move |_format, out| output::write_json(&schema, out))
        }
        AutoTaggingCommand::Delete { id } => {
            auto_tagging::Delete::call(client, *id).await?;
            Outcome::Receipt(Receipt::with_ids("delete", "Auto Tagging", &[*id]))
        }
        // Read in [`prepare`] and sent by [`run`].
        AutoTaggingCommand::Create { .. } | AutoTaggingCommand::Update { .. } => {
            return Err(crate::error::CliError::not_sent_here());
        }
    })
}

fn render(
    rules: &[AutoTaggingResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&AutoTaggingView { rules }, output, None, out)
}

fn rule_object(rule: &AutoTaggingResource) -> impl output::Render {
    output::Object {
        value: rule,
        view: AutoTaggingView {
            rules: slice::from_ref(rule),
        },
    }
}

/// The rule's tag ids joined with `", "` (empty when null/absent).
fn tag_list(rule: &AutoTaggingResource) -> String {
    rule.tags.as_ref().map_or_default(|tags| {
        tags.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    })
}

/// The number of specifications on a rule (0 when null/absent).
fn spec_count(rule: &AutoTaggingResource) -> usize {
    rule.specifications.as_ref().map_or(0, Vec::len)
}

struct AutoTaggingView<'a> {
    rules: &'a [AutoTaggingResource],
}
impl output::Render for AutoTaggingView<'_> {
    type Data = [AutoTaggingResource];
    fn data(&self) -> &Self::Data {
        self.rules
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["ID", "Name", "Remove Tags Automatically", "Tags", "Specs"];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let rules = self.rules;
        rules
            .iter()
            .map(|r| {
                vec![
                    opt(r.id.as_ref()),
                    flat(r.name.as_ref()),
                    flag(r.remove_tags_automatically.as_ref(), mode.is_table()),
                    tag_list(r),
                    spec_count(r).to_string(),
                ]
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some(NO_AUTO_TAGGING_RULES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonarr_core::models::AutoTaggingSpecificationSchema;

    fn rows(rules: &[AutoTaggingResource], mode: OutputFormat) -> Vec<Vec<String>> {
        output::Render::rows(&AutoTaggingView { rules }, mode)
    }

    fn sample() -> AutoTaggingResource {
        AutoTaggingResource {
            id: Some(crate::utils::test_ids::id(4)),
            name: Some("anime".to_string()),
            remove_tags_automatically: Some(true),
            tags: Some(vec![
                crate::utils::test_ids::id(1),
                crate::utils::test_ids::id(3),
            ]),
            specifications: Some(vec![AutoTaggingSpecificationSchema {
                name: Some("Anime".to_string()),
                implementation: Some("SeriesTypeSpecification".to_string()),
                ..Default::default()
            }]),
            ..Default::default()
        }
    }

    #[test]
    fn rows_humanize_the_flag_in_table_mode() {
        assert_eq!(
            rows(&[sample()], OutputFormat::Table)[0],
            ["4", "anime", "Yes", "1, 3", "1"]
        );
        let mut rule = sample();
        rule.remove_tags_automatically = Some(false);
        assert_eq!(rows(&[rule], OutputFormat::Table)[0][2], "No");
    }

    #[test]
    fn rows_keep_the_raw_flag_for_csv() {
        assert_eq!(
            rows(&[sample()], OutputFormat::Csv)[0],
            ["4", "anime", "true", "1, 3", "1"]
        );
        let mut rule = sample();
        rule.remove_tags_automatically = Some(false);
        assert_eq!(rows(&[rule], OutputFormat::Csv)[0][2], "false");
    }

    #[test]
    fn rows_leave_tags_empty_and_count_zero_specs_when_null() {
        let mut rule = sample();
        rule.tags = None;
        rule.specifications = None;
        let row = &rows(&[rule], OutputFormat::Table)[0];
        assert_eq!(row[3], "");
        assert_eq!(row[4], "0");
        let mut absent = sample();
        absent.tags = None;
        absent.specifications = None;
        let absent_row = &rows(&[absent], OutputFormat::Table)[0];
        assert_eq!(absent_row[3], "");
        assert_eq!(absent_row[4], "0");
    }

    #[test]
    fn no_rules_build_no_rows_for_the_empty_state() {
        assert_eq!(rows(&[], OutputFormat::Table), [] as [Vec<String>; 0]);
    }
}
