//! Provider redaction and rendering.

use sonarr_core::client::providers::ProviderResource;
use sonarr_core::redact::{Redacted, Secrets};
use std::borrow::Cow;

use super::dispatch::CliProvider;
use crate::output::detail::DetailView;
use crate::output::{self, Out, OutputFormat};
use crate::utils::provider::{field_lines, find_implementation, render_fields};

/// The single redaction boundary for every provider resource rendered by the
/// CLI: the resource as core's [`Redacted`] presents it.
fn redacted<R: ProviderResource>(value: &R, secrets: &Secrets) -> crate::error::Result<R> {
    let redacted = Redacted::new(value, secrets)?;
    Ok(serde_json::from_value(redacted.to_json_value())?)
}

pub(crate) fn render_summary<K: CliProvider>(
    values: &[K::Resource],
    secrets: &Secrets,
    output: OutputFormat,
    out: &mut Out<'_>,
) -> crate::error::Result<()> {
    let values = values
        .iter()
        .map(|value| redacted(value, secrets))
        .collect::<crate::error::Result<Vec<_>>>()?;
    output::emit(&SummaryView::<K> { values: &values }, output, None, out)
}

pub(crate) fn render_get<K: CliProvider>(
    value: &K::Resource,
    secrets: &Secrets,
    output: OutputFormat,
    out: &mut Out<'_>,
) -> crate::error::Result<()> {
    output::emit(
        &ProviderDetail::<K> {
            value: &redacted(value, secrets)?,
        },
        output,
        None,
        out,
    )
}

pub(crate) fn render_schema<K: CliProvider>(
    templates: &[K::Resource],
    implementation: Option<&str>,
    secrets: &Secrets,
    output: OutputFormat,
    out: &mut Out<'_>,
) -> crate::error::Result<()> {
    let templates = templates
        .iter()
        .map(|value| redacted(value, secrets))
        .collect::<crate::error::Result<Vec<_>>>()?;
    if let Some(wanted) = implementation {
        let impls: Vec<_> = templates
            .iter()
            .map(|t| t.implementation().unwrap_or_default().to_owned())
            .collect();
        let template = find_implementation(&impls, wanted)
            .and_then(|idx| templates.get(idx))
            .ok_or_else(|| {
                crate::error::CliError::Usage(format!(
                    "no {} implementation matching '{wanted}'",
                    K::SCHEMA_NOUN
                ))
            })?;
        output::emit(&SchemaDetail::<K> { template }, output, None, out)
    } else {
        output::emit(
            &SchemaListView::<K> {
                templates: &templates,
            },
            output,
            None,
            out,
        )
    }
}

/// One CSV column per provider field, named by its machine name.
fn field_headers(value: &impl ProviderResource) -> impl Iterator<Item = Cow<'_, str>> {
    value
        .fields()
        .iter()
        .map(|field| output::flat(field.name.as_ref()).into())
}

/// The CSV cells of a provider's fields, in [`field_headers`] order.
fn field_cells(value: &impl ProviderResource) -> impl Iterator<Item = String> + '_ {
    value.fields().iter().map(|field| {
        field
            .value
            .as_ref()
            .map_or_else(String::new, output::csv_value)
    })
}

/// The table card of one schema template: its implementation and fields.
fn schema_card<K: CliProvider>(template: &K::Resource) -> String {
    let mut text = format!(
        "Implementation: {}\n",
        template.implementation().unwrap_or_default()
    );
    append_fields::<K>(template, &mut text);
    text.strip_suffix('\n').unwrap_or(&text).to_owned()
}

fn append_fields<K: CliProvider>(value: &K::Resource, text: &mut String) {
    if let Some(fields) = K::present_fields(value) {
        text.push_str("Fields:\n");
        text.push_str(&render_fields(fields));
        text.push('\n');
    }
}

pub(crate) fn render_detail<K: CliProvider>(value: &K::Resource, color: bool) -> String {
    let name = value.name().unwrap_or_default();
    let title = if name.is_empty() {
        value
            .id()
            .map_or_default(|id| format!("{} {id}", K::TITLE_FALLBACK))
    } else {
        name.to_owned()
    };
    let mut view = DetailView::new(title);
    if let Some(id) = value.id() {
        view.badge(format!("id {id}"));
    }
    let implementation = value.implementation().unwrap_or_default();
    if !implementation.is_empty() {
        view.badge(implementation);
    }
    K::decorate(value, &mut view);
    let lines = field_lines(value.fields());
    if !lines.is_empty() {
        view.fields(Some("Fields"), lines);
    }
    view.render(color)
}

struct SummaryView<'a, K: CliProvider> {
    values: &'a [K::Resource],
}
impl<K: CliProvider> output::Render for SummaryView<'_, K> {
    type Data = [K::Resource];
    fn data(&self) -> &Self::Data {
        self.values
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<Cow<'_, str>> {
        K::SUMMARY_HEADERS.iter().map(|h| (*h).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        self.values
            .iter()
            .map(|v| K::summary_row(v, mode))
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some(K::EMPTY)
    }
}

struct SchemaListView<'a, K: CliProvider> {
    templates: &'a [K::Resource],
}
impl<K: CliProvider> output::Render for SchemaListView<'_, K> {
    type Data = [K::Resource];
    fn data(&self) -> &Self::Data {
        self.templates
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<Cow<'_, str>> {
        K::SCHEMA_HEADERS.iter().map(|h| (*h).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        self.templates
            .iter()
            .map(|v| K::schema_row(v, mode))
            .collect()
    }
}

struct ProviderDetail<'a, K: CliProvider> {
    value: &'a K::Resource,
}
impl<K: CliProvider> output::Render for ProviderDetail<'_, K> {
    type Data = K::Resource;
    fn data(&self) -> &Self::Data {
        self.value
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<Cow<'_, str>> {
        K::SUMMARY_HEADERS
            .iter()
            .map(|h| Cow::Borrowed(*h))
            .chain(field_headers(self.value))
            .collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        vec![
            K::summary_row(self.value, mode)
                .into_iter()
                .chain(field_cells(self.value))
                .collect(),
        ]
    }
    fn detail(&self, color: bool) -> crate::error::Result<Option<String>> {
        Ok(Some(render_detail::<K>(self.value, color)))
    }
}

struct SchemaDetail<'a, K: CliProvider> {
    template: &'a K::Resource,
}
impl<K: CliProvider> output::Render for SchemaDetail<'_, K> {
    type Data = K::Resource;
    fn data(&self) -> &Self::Data {
        self.template
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<Cow<'_, str>> {
        K::SCHEMA_HEADERS
            .iter()
            .map(|h| Cow::Borrowed(*h))
            .chain(field_headers(self.template))
            .collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        vec![
            K::schema_row(self.template, mode)
                .into_iter()
                .chain(field_cells(self.template))
                .collect(),
        ]
    }
    fn detail(&self, _color: bool) -> crate::error::Result<Option<String>> {
        Ok(Some(
            output::visible(&schema_card::<K>(self.template)).into_owned(),
        ))
    }
}
