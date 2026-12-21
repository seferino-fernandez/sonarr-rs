//! `sonarr tags`: manage tags.

use std::slice;

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::tags;
use sonarr_core::SonarrClient;
use sonarr_core::models::{TagDetailsResource, TagResource};

use crate::output::detail::DetailView;
use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flat, opt};

/// `tags` subcommands.
#[derive(Subcommand)]
pub(crate) enum TagCommand {
    /// List all tags.
    List,
    /// Show a single tag by id.
    Get {
        /// Tag id.
        id: sonarr_core::models::TagId,
    },
    /// Create a tag.
    Create {
        /// Tag label.
        label: String,
    },
    /// Delete a tag.
    Delete {
        /// Tag id.
        id: sonarr_core::models::TagId,
    },
    /// List tags with every attached entity category.
    Details,
    /// Show every entity attached to one tag.
    Detail {
        /// Tag id.
        id: sonarr_core::models::TagId,
    },
    /// Rename a tag.
    Update {
        /// Tag id.
        id: sonarr_core::models::TagId,
        /// New tag label.
        #[arg(long)]
        label: String,
    },
}

/// Runs a `tags` subcommand.
pub(crate) async fn run(
    command: &TagCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match command {
        TagCommand::List => {
            let tags = tags::List::call(client, ()).await?;
            Outcome::list(move |format, out| render(&tags, format, out))
        }
        TagCommand::Get { id } => {
            let tag = tags::Get::call(client, *id).await?;
            Outcome::detail(move |format, out| render_get(&tag, format, out))
        }
        TagCommand::Create { label } => {
            let tag = tags::Create::call(
                client,
                TagResource {
                    label: Some(label.clone()),
                    ..TagResource::default()
                },
            )
            .await?;
            Outcome::detail(move |format, out| output::emit(&tag_object(&tag), format, None, out))
        }
        TagCommand::Delete { id } => {
            tags::Delete::call(client, *id).await?;
            Outcome::Receipt(Receipt::with_ids("delete", "Tag", &[*id]))
        }
        TagCommand::Details => {
            let details = tags::Details::call(client, ()).await?;
            Outcome::list(move |format, out| render_details(&details, format, out))
        }
        TagCommand::Detail { id } => {
            let detail = tags::Detail::call(client, *id).await?;
            Outcome::detail(move |format, out| render_detail(&detail, format, out))
        }
        TagCommand::Update { id, label } => {
            let tag = tags::Update::call(
                client,
                TagResource {
                    id: Some(*id),
                    label: Some(label.clone()),
                    ..TagResource::default()
                },
            )
            .await?;
            Outcome::detail(move |format, out| output::emit(&tag_object(&tag), format, None, out))
        }
    })
}

const DETAIL_HEADERS: [&str; 10] = [
    "ID",
    "Label",
    "Series",
    "Delay Profiles",
    "Import Lists",
    "Notifications",
    "Release Profiles",
    "Indexers",
    "Download Clients",
    "Auto Tags",
];

fn render_details(
    details: &[TagDetailsResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&RenderDetailsView { details }, output, None, out)
}

fn render_detail(
    detail: &TagDetailsResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&TagDetailView { detail }, output, None, out)
}

fn detail_count_rows(details: &[TagDetailsResource]) -> Vec<Vec<String>> {
    details
        .iter()
        .map(|detail| {
            vec![
                opt(detail.id.as_ref()),
                flat(detail.label.as_ref()),
                id_count(detail.series_ids.as_ref()),
                id_count(detail.delay_profile_ids.as_ref()),
                id_count(detail.import_list_ids.as_ref()),
                id_count(detail.notification_ids.as_ref()),
                id_count(detail.restriction_ids.as_ref()),
                id_count(detail.indexer_ids.as_ref()),
                id_count(detail.download_client_ids.as_ref()),
                id_count(detail.auto_tag_ids.as_ref()),
            ]
        })
        .collect()
}

fn detail_id_row(detail: &TagDetailsResource) -> Vec<String> {
    vec![
        opt(detail.id.as_ref()),
        flat(detail.label.as_ref()),
        id_list(detail.series_ids.as_ref()),
        id_list(detail.delay_profile_ids.as_ref()),
        id_list(detail.import_list_ids.as_ref()),
        id_list(detail.notification_ids.as_ref()),
        id_list(detail.restriction_ids.as_ref()),
        id_list(detail.indexer_ids.as_ref()),
        id_list(detail.download_client_ids.as_ref()),
        id_list(detail.auto_tag_ids.as_ref()),
    ]
}

fn id_count<T>(ids: Option<&Vec<T>>) -> String {
    ids.map_or(0, Vec::len).to_string()
}

fn id_list<T: std::fmt::Display>(ids: Option<&Vec<T>>) -> String {
    ids.map_or_default(|values| {
        values
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<String>>()
            .join(",")
    })
}

fn render_tag_details(detail: &TagDetailsResource, color: bool) -> String {
    let label = flat(detail.label.as_ref());
    let title = if label.is_empty() {
        detail.id.map_or_else(String::new, |id| format!("tag {id}"))
    } else {
        label
    };
    let mut view = DetailView::new(title);
    if let Some(id) = detail.id {
        view.badge(format!("id {id}"));
    }
    let values = detail_id_row(detail);
    view.fields(
        None,
        DETAIL_HEADERS
            .iter()
            .skip(2)
            .zip(values.into_iter().skip(2))
            .map(|(header, value)| ((*header).to_string(), value))
            .collect(),
    );
    view.render(color)
}

fn render(
    tags: &[TagResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&TagView { tags }, output, None, out)
}

fn tag_object(tag: &TagResource) -> impl output::Render {
    output::Object {
        value: tag,
        view: TagView {
            tags: slice::from_ref(tag),
        },
    }
}

/// Renders the `tags get` detail card (title = label, `id N` badge, no fields).
fn render_tag_detail(t: &TagResource, color: bool) -> String {
    let title = {
        let label = flat(t.label.as_ref());
        if label.is_empty() {
            t.id.map_or_default(|n| format!("tag {n}"))
        } else {
            label
        }
    };
    let mut view = DetailView::new(title);
    if let Some(id) = t.id {
        view.badge(format!("id {id}"));
    }
    view.render(color)
}

/// Renders a single tag as a JSON object, a CSV row or a table detail card.
fn render_get(
    item: &TagResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(
        &output::Detail {
            list: tag_object(item),
            card: |color| render_tag_detail(item, color),
        },
        output,
        None,
        out,
    )
}

struct RenderDetailsView<'a> {
    details: &'a [TagDetailsResource],
}
impl output::Render for RenderDetailsView<'_> {
    type Data = [TagDetailsResource];
    fn data(&self) -> &Self::Data {
        self.details
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers: &[&str] = &DETAIL_HEADERS;
        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        let details = self.details;

        detail_count_rows(details)
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No tag details.")
    }
}

struct TagView<'a> {
    tags: &'a [TagResource],
}
impl output::Render for TagView<'_> {
    type Data = [TagResource];
    fn data(&self) -> &Self::Data {
        self.tags
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["ID", "Label"];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        let tags = self.tags;

        let rows: Vec<Vec<String>> = tags
            .iter()
            .map(|t| vec![opt(t.id.as_ref()), flat(t.label.as_ref())])
            .collect();
        rows
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No tags.")
    }
}

struct TagDetailView<'a> {
    detail: &'a TagDetailsResource,
}
impl output::Render for TagDetailView<'_> {
    type Data = TagDetailsResource;
    fn data(&self) -> &Self::Data {
        self.detail
    }
    fn headers(&self, __mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        DETAIL_HEADERS.iter().map(|h| (*h).into()).collect()
    }
    fn rows(&self, __mode: OutputFormat) -> Vec<Vec<String>> {
        vec![detail_id_row(self.detail)]
    }
    fn detail(&self, color: bool) -> crate::error::Result<Option<String>> {
        Ok(Some(render_tag_details(self.detail, color)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(id: i32, label: &str) -> TagResource {
        TagResource {
            id: Some(crate::utils::test_ids::id(id)),
            label: Some(label.to_string()),
            extra: sonarr_core::models::UnknownFields::default(),
        }
    }

    #[test]
    fn detail_shows_label_title_and_id_badge() {
        let out = render_tag_detail(&tag(3, "documentary"), false);
        assert!(out.starts_with("documentary"), "title is the label: {out}");
        assert!(out.contains("id 3"), "id badge present: {out}");
    }

    #[test]
    fn detail_falls_back_to_tag_id_when_label_empty() {
        let t = TagResource {
            id: Some(crate::utils::test_ids::id(7)),
            label: None,
            extra: sonarr_core::models::UnknownFields::default(),
        };
        let out = render_tag_detail(&t, false);
        assert!(out.starts_with("tag 7"), "fallback title: {out}");
    }

    #[test]
    fn detail_color_toggles_ansi() {
        let t = tag(3, "documentary");
        assert!(render_tag_detail(&t, true).contains('\u{1b}'));
        assert!(!render_tag_detail(&t, false).contains('\u{1b}'));
    }

    fn tag_details() -> TagDetailsResource {
        TagDetailsResource {
            id: Some(crate::utils::test_ids::id(3)),
            label: Some("documentary".to_string()),
            series_ids: Some(vec![
                crate::utils::test_ids::id(10),
                crate::utils::test_ids::id(11),
            ]),
            delay_profile_ids: Some(vec![crate::utils::test_ids::id(20)]),
            import_list_ids: Some(vec![
                crate::utils::test_ids::id(30),
                crate::utils::test_ids::id(31),
                crate::utils::test_ids::id(32),
            ]),
            notification_ids: Some(vec![]),
            restriction_ids: Some(vec![
                crate::utils::test_ids::id(40),
                crate::utils::test_ids::id(41),
            ]),
            indexer_ids: None,
            download_client_ids: None,
            auto_tag_ids: Some(vec![crate::utils::test_ids::id(50)]),
            excluded_release_profile_ids: None,
            extra: sonarr_core::models::UnknownFields::default(),
        }
    }

    #[test]
    fn details_list_projects_counts_for_every_holder_category() {
        assert_eq!(
            detail_count_rows(&[tag_details()]),
            vec![vec![
                "3".to_string(),
                "documentary".to_string(),
                "2".to_string(),
                "1".to_string(),
                "3".to_string(),
                "0".to_string(),
                "2".to_string(),
                "0".to_string(),
                "0".to_string(),
                "1".to_string(),
            ]]
        );
    }

    #[test]
    fn detail_projects_full_id_lists_for_csv_and_table() {
        let detail = tag_details();
        assert_eq!(
            detail_id_row(&detail),
            vec![
                "3".to_string(),
                "documentary".to_string(),
                "10,11".to_string(),
                "20".to_string(),
                "30,31,32".to_string(),
                String::new(),
                "40,41".to_string(),
                String::new(),
                String::new(),
                "50".to_string(),
            ]
        );

        let rendered = render_tag_details(&detail, false);
        assert!(rendered.contains("Series"));
        assert!(rendered.contains("10,11"));
        assert!(rendered.contains("Release Profiles"));
        assert!(rendered.contains("40,41"));
        assert!(rendered.contains("Auto Tags"));
        assert!(rendered.contains("50"));
    }

    #[test]
    fn detail_json_shape_is_a_singular_raw_object() {
        let value = serde_json::to_value(tag_details()).expect("tag detail serializes");
        assert!(value.is_object());
        assert_eq!(value["seriesIds"], serde_json::json!([10, 11]));
        assert_eq!(value["restrictionIds"], serde_json::json!([40, 41]));
    }
}
