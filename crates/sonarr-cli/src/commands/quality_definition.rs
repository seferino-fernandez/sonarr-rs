//! `sonarr quality-definitions`: read and replace quality definitions.

use std::io::Read;
use std::slice;

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::quality_definitions;
use sonarr_core::SonarrClient;
use sonarr_core::models::QualityDefinitionResource;

use crate::output::{self, Outcome, OutputFormat, flat, format, opt};
use crate::utils::input::read_json;

/// `quality-definitions` subcommands.
#[derive(Subcommand)]
pub(crate) enum QualityDefinitionCommand {
    /// List all quality definitions.
    List,
    /// Show a single quality definition by id.
    Get {
        /// Quality definition id.
        id: sonarr_core::models::QualityDefinitionId,
    },
    /// Replace a quality definition from a complete JSON object (id read from the body).
    Update {
        /// Path to a JSON quality-definition object, or `-` to read stdin.
        source: String,
    },
    /// Bulk-replace all definitions from a JSON array (file, or `-` for stdin).
    BulkEdit {
        /// Path to a JSON array of definitions, or `-` to read stdin.
        source: String,
    },
    /// Show the server-enforced min/max size bounds.
    Limits,
}

/// A `quality-definitions` subcommand with its JSON input already read and parsed.
pub(crate) enum Request<'a> {
    /// `quality-definitions update`.
    Update(QualityDefinitionResource),
    /// `quality-definitions bulk-edit`.
    BulkEdit(Vec<QualityDefinitionResource>),
    /// A subcommand that reads no JSON input.
    Other(&'a QualityDefinitionCommand),
}

/// Reads and parses a `quality-definitions` subcommand's JSON input, from
/// `stdin` for a `-` source. Runs before configuration is read, so malformed
/// `SOURCE` JSON fails without touching config or Sonarr.
pub(crate) fn prepare<'a>(
    command: &'a QualityDefinitionCommand,
    stdin: &mut dyn Read,
) -> crate::error::Result<Request<'a>> {
    Ok(match command {
        QualityDefinitionCommand::Update { source } => {
            Request::Update(read_json(source, "quality definition JSON", stdin)?)
        }
        QualityDefinitionCommand::BulkEdit { source } => {
            Request::BulkEdit(read_json(source, "quality definitions JSON", stdin)?)
        }
        other @ (QualityDefinitionCommand::List
        | QualityDefinitionCommand::Get { .. }
        | QualityDefinitionCommand::Limits) => Request::Other(other),
    })
}

/// Sends a prepared `quality-definitions` request and returns its result.
pub(crate) async fn run(
    request: Request<'_>,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match request {
        Request::Update(def) => {
            let updated = quality_definitions::Update::call(client, def).await?;
            Outcome::detail(move |format, out| {
                output::emit(&definition_object(&updated), format, None, out)
            })
        }
        Request::BulkEdit(definitions) => {
            let updated = quality_definitions::BulkUpdate::call(client, definitions).await?;
            Outcome::list(move |format, out| render(&updated, format, out))
        }
        Request::Other(command) => run_command(command, client).await?,
    })
}

/// Runs a `quality-definitions` subcommand that reads no JSON input.
async fn run_command(
    command: &QualityDefinitionCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match command {
        QualityDefinitionCommand::List => {
            let definitions = quality_definitions::List::call(client, ()).await?;
            Outcome::list(move |format, out| render(&definitions, format, out))
        }
        QualityDefinitionCommand::Get { id } => {
            let definition = quality_definitions::Get::call(client, *id).await?;
            Outcome::detail(move |format, out| {
                output::emit(&definition_object(&definition), format, None, out)
            })
        }
        QualityDefinitionCommand::Limits => {
            let limits = quality_definitions::Limits::call(client, ()).await?;
            Outcome::detail(move |format, out| render_limits(&limits, format, out))
        }
        QualityDefinitionCommand::Update { .. } | QualityDefinitionCommand::BulkEdit { .. } => {
            return Err(crate::error::CliError::not_sent_here());
        }
    })
}

fn render(
    definitions: &[QualityDefinitionResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&QualityDefinitionView { definitions }, output, None, out)
}

fn definition_object(definition: &QualityDefinitionResource) -> impl output::Render {
    output::Object {
        value: definition,
        view: QualityDefinitionView {
            definitions: slice::from_ref(definition),
        },
    }
}

fn render_limits(
    limits: &sonarr_core::models::QualityDefinitionLimitsResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&LimitsView { limits }, output, None, out)
}

struct QualityDefinitionView<'a> {
    definitions: &'a [QualityDefinitionResource],
}
impl output::Render for QualityDefinitionView<'_> {
    type Data = [QualityDefinitionResource];
    fn data(&self) -> &Self::Data {
        self.definitions
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = [
            "ID",
            "Title",
            "Weight",
            "MinSize",
            "MaxSize",
            "PreferredSize",
        ];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let definitions = self.definitions;
        definitions
            .iter()
            .map(|d| {
                let max_size = if mode.is_table() {
                    format::size_or_unlimited(d.max_size.as_ref())
                } else {
                    opt(d.max_size.as_ref())
                };
                vec![
                    opt(d.id.as_ref()),
                    flat(d.title.as_ref()),
                    opt(d.weight.as_ref()),
                    opt(d.min_size.as_ref()),
                    max_size,
                    opt(d.preferred_size.as_ref()),
                ]
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No quality definitions.")
    }
}

struct LimitsView<'a> {
    limits: &'a sonarr_core::models::QualityDefinitionLimitsResource,
}
impl output::Render for LimitsView<'_> {
    type Data = sonarr_core::models::QualityDefinitionLimitsResource;
    fn data(&self) -> &Self::Data {
        self.limits
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers: &[&str] = &["Min", "Max"];
        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        let limits = self.limits;

        vec![vec![opt(limits.min.as_ref()), opt(limits.max.as_ref())]]
    }
}

#[cfg(test)]
mod tests {
    use sonarr_core::models::QualityDefinitionResource;

    fn rows(
        definitions: &[QualityDefinitionResource],
        mode: crate::output::OutputFormat,
    ) -> Vec<Vec<String>> {
        crate::output::Render::rows(&super::QualityDefinitionView { definitions }, mode)
    }

    fn unbounded_definition() -> QualityDefinitionResource {
        QualityDefinitionResource {
            max_size: None,
            ..Default::default()
        }
    }

    #[test]
    fn quality_definition_noun_is_wired() {
        let cli = crate::cli::Cli::command();
        let noun = cli
            .get_subcommands()
            .find(|c| c.get_name() == "quality-definitions")
            .expect("quality-definition noun present");
        let actions: Vec<&str> = noun
            .get_subcommands()
            .map(clap::Command::get_name)
            .collect();
        for action in ["list", "get", "update", "bulk-edit", "limits"] {
            assert!(actions.contains(&action), "missing action {action}");
        }
    }

    #[test]
    fn max_size_null_humanized_in_table_only() {
        // MaxSize is column index 4 (ID, Title, Weight, MinSize, MaxSize, ...).
        assert_eq!(
            rows(
                &[unbounded_definition()],
                crate::output::OutputFormat::Table
            )[0][4],
            "unlimited"
        );
        assert_eq!(
            rows(&[unbounded_definition()], crate::output::OutputFormat::Csv)[0][4],
            ""
        );
    }
}
