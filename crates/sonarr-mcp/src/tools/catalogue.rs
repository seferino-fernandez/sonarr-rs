//! The tool table, built from the operation catalogue: every tool's
//! definition, its argument policy, and the call that decodes its arguments
//! once and runs it.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use rmcp::model::{CallToolResult, JsonObject, Tool, ToolAnnotations};
use serde_json::Value;
use sonarr_catalog::mcp::McpOperation;
use sonarr_catalog::{Operation, Visitor, visit};

use super::arguments::decode;
use super::handler::AppTools;
use super::schema::{close_object_map, input_schema, output_schema};
use super::types::{ToolError, ToolOutput};

/// A tool call whose arguments are decoded and checked, ready to run.
pub(super) type ToolFuture<'a> = Pin<Box<dyn Future<Output = CallToolResult> + Send + 'a>>;

/// A tool call that passed every check of its arguments.
pub(super) struct Prepared<'a> {
    /// Runs the call.
    pub(super) run: ToolFuture<'a>,
    /// Whether the caller is asked to confirm it first.
    pub(super) needs_confirm: bool,
}

/// Decodes and checks a tool's arguments into the call that runs it, or
/// returns the `invalid_arguments` refusal.
pub(super) type Prepare = for<'a> fn(&'a AppTools, Value) -> Result<Prepared<'a>, String>;

/// One tool: its advertised definition and the facts every call checks.
pub(super) struct Entry {
    /// The tool as advertised, its input schema closed.
    pub(super) tool: Tool,
    /// The argument names its input schema declares.
    pub(super) declared_keys: Box<[Box<str>]>,
    /// Whether its policy only reads.
    pub(super) read_only: bool,
    /// Decodes its arguments and builds the call.
    pub(super) prepare: Prepare,
}

/// One entry for every operation the MCP server exposes, in catalogue order.
pub(super) fn entries() -> Vec<Entry> {
    struct Entries(Vec<Entry>);

    impl Visitor for Entries {
        fn operation<O: Operation>(&mut self) {}

        fn tool<O: McpOperation>(&mut self) {
            if let Some(tool) = tool::<O>() {
                self.0.push(entry::<O>(tool));
            }
        }
    }

    let mut entries = Entries(Vec::new());
    visit(&mut entries);
    entries.0
}

fn entry<O: McpOperation>(mut tool: Tool) -> Entry {
    close_object_map(Arc::make_mut(&mut tool.input_schema));
    let declared_keys = tool
        .input_schema
        .get("properties")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|properties| properties.keys().map(|key| key.as_str().into()))
        .collect();
    let policy = O::SPEC.policy;
    Entry {
        tool,
        declared_keys,
        read_only: policy.read_only,
        prepare: prepare::<O>,
    }
}

/// The tool an operation's MCP face and policy describe, when it has one.
///
/// The title is set both at the top level and in the annotations, because
/// clients read either one.
fn tool<O: McpOperation>() -> Option<Tool> {
    let face = O::SPEC.adapters.mcp?;
    let policy = O::SPEC.policy;
    let input: JsonObject = input_schema::<O::Args>();
    Some(
        Tool::new_with_raw(face.name, Some(face.description.get()), input)
            .with_title(face.title)
            .with_raw_output_schema(Arc::new(output_schema::<O::Result>()))
            .with_annotations(ToolAnnotations::from_raw(
                Some(face.title.to_owned()),
                Some(policy.read_only),
                Some(policy.is_destructive()),
                Some(policy.idempotent),
                Some(policy.open_world),
            )),
    )
}

/// Decodes the arguments of operation `O`, checks them, and builds the call
/// that runs it and redacts its result once.
fn prepare<O: McpOperation>(tools: &AppTools, arguments: Value) -> Result<Prepared<'_>, String> {
    let refuse = |reason: String| format!("invalid_arguments: {reason}");
    let args = decode::<O::Args>(arguments).map_err(refuse)?;
    let (params, shape) = O::params(args).map_err(|invalid| refuse(invalid.0))?;
    let needs_confirm = O::needs_confirmation(&params);
    let run = Box::pin(async move {
        match O::call(&tools.client, params).await {
            Ok(output) => {
                let result = O::result(output, shape);
                ToolOutput::new(&result, tools.client.secrets())
                    .into_result()
                    .unwrap_or_else(ToolError::into_result)
            }
            Err(error) => ToolError::of_call(&error, O::SPEC.policy.read_only).into_result(),
        }
    });
    Ok(Prepared { run, needs_confirm })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::entries;

    #[test]
    fn every_tool_sets_its_hints_and_no_read_only_tool_is_destructive() {
        for entry in entries() {
            let hints = entry
                .tool
                .annotations
                .as_ref()
                .expect("every tool has hints");
            assert_eq!(entry.read_only, hints.read_only_hint == Some(true));
            assert!(
                hints.destructive_hint.is_some(),
                "{} must set destructiveHint explicitly",
                entry.tool.name
            );
            if entry.read_only {
                assert_eq!(
                    hints.destructive_hint,
                    Some(false),
                    "{} is read-only and must set destructiveHint to false",
                    entry.tool.name
                );
            }
        }
    }

    #[test]
    fn every_tool_has_a_title_twice_and_an_output_schema() {
        for entry in entries() {
            let tool = &entry.tool;
            let title = tool.title.as_deref().expect("a top-level title");
            let annotated = tool.annotations.as_ref().and_then(|a| a.title.as_deref());
            assert_eq!(annotated, Some(title), "{}", tool.name);
            let first = title.chars().next().expect("a non-empty title");
            assert!(first.is_uppercase(), "{}", tool.name);
            let output = tool.output_schema.as_ref().expect("an output schema");
            assert_eq!(
                output.get("type").and_then(|t| t.as_str()),
                Some("object"),
                "{}",
                tool.name
            );
        }
    }

    #[test]
    fn tool_names_are_unique_verb_noun_names() {
        let entries = entries();
        let names: BTreeSet<_> = entries
            .iter()
            .map(|entry| entry.tool.name.as_ref())
            .collect();
        assert_eq!(names.len(), entries.len());
        for name in names {
            let words: Vec<_> = name.split('_').collect();
            assert!(words.len() >= 3 && words[0] == "sonarr", "{name}");
        }
    }
}
