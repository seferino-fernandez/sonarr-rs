//! Notification command data.
use super::macros::{provider_command, provider_data};
use super::{CliProvider, Input, Operation, ProviderCommand};
use crate::output::OutputFormat;
use crate::output::detail::DetailView;
use crate::output::detail::push_field;
use crate::output::{flag, flat, opt};
use clap::Subcommand;
use sonarr_core::client::providers::Notification;
use std::convert::Infallible;

provider_command!(
    NotificationCommand,
    Notification,
    [" `notification` subcommands."],
    [" List configured notification connections."],
    [" Show one notification by id (secret fields redacted)."],
    " Notification id.",
    [" List available notification implementations; filter for one full template."],
    [
        " Create a notification from a JSON file (or `-` for stdin).",
        "",
        " Build the JSON from",
        " `sonarr notifications schema --implementation <X> --output json` and fill in",
        " the real secret values: a field still holding `********` is rejected",
        " before any request."
    ],
    [
        " Replace a notification from JSON (must include its id); file or `-` for stdin.",
        "",
        " Edit the output of `sonarr notifications get --id <ID> --output json` and leave",
        " `********` in place to keep the stored secret."
    ],
    [" Test an existing notification's configuration by id."],
    [" Test every configured notification."],
    [" Delete a notification by id."]
);

impl CliProvider for Notification {
    provider_data!(
        Infallible,
        "notification",
        "Notification",
        "notification",
        "No notifications configured."
    );
    const SUMMARY_HEADERS: &'static [&'static str] = &[
        "ID",
        "Name",
        "Implementation",
        "On Grab",
        "On Download",
        "On Upgrade",
    ];
    const SCHEMA_HEADERS: &'static [&'static str] = &["Implementation", "Config Contract"];
    fn summary_row(n: &Self::Resource, mode: OutputFormat) -> Vec<String> {
        vec![
            opt(n.id.as_ref()),
            flat(n.name.as_ref()),
            flat(n.implementation.as_ref()),
            flag(n.on_grab.as_ref(), mode.is_table()),
            flag(n.on_download.as_ref(), mode.is_table()),
            flag(n.on_upgrade.as_ref(), mode.is_table()),
        ]
    }
    fn schema_row(t: &Self::Resource, _mode: OutputFormat) -> Vec<String> {
        vec![
            flat(t.implementation.as_ref()),
            flat(t.config_contract.as_ref()),
        ]
    }
    fn decorate(n: &Self::Resource, view: &mut DetailView) {
        let mut fields: Vec<(String, String)> = Vec::new();
        push_field(&mut fields, "On Grab", flag(n.on_grab.as_ref(), true));
        push_field(
            &mut fields,
            "On Download",
            flag(n.on_download.as_ref(), true),
        );
        push_field(&mut fields, "On Upgrade", flag(n.on_upgrade.as_ref(), true));
        if !fields.is_empty() {
            view.fields(None, fields);
        }
    }
}

#[cfg(test)]
mod tests {
    use sonarr_core::models::NotificationResource;

    fn render_notification_detail(value: &NotificationResource, color: bool) -> String {
        crate::commands::provider::render::render_detail::<Notification>(value, color)
    }
    fn summary_rows(items: &[NotificationResource], mode: OutputFormat) -> Vec<Vec<String>> {
        items
            .iter()
            .map(|item| Notification::summary_row(item, mode))
            .collect()
    }

    use super::*;
    use sonarr_core::models::Field;

    fn sample() -> NotificationResource {
        NotificationResource {
            id: Some(crate::utils::test_ids::id(4)),
            name: Some("Discord".to_string()),
            implementation: Some("Discord".to_string()),
            on_grab: Some(true),
            on_download: Some(false),
            on_upgrade: Some(true),
            fields: Some(vec![Field {
                order: Some(1),
                name: Some("username".to_string()),
                label: Some("Username".to_string()),
                value: Some(serde_json::json!("sonarr-bot")),
                ..Field::default()
            }]),
            ..Default::default()
        }
    }

    #[test]
    fn summary_rows_humanize_triggers_for_table_only() {
        let table = summary_rows(&[sample()], OutputFormat::Table);
        assert_eq!(table[0], ["4", "Discord", "Discord", "Yes", "No", "Yes"]);
        let csv = summary_rows(&[sample()], OutputFormat::Csv);
        assert_eq!(csv[0][3..], ["true", "false", "true"]);
    }

    #[test]
    fn detail_shows_title_badges_triggers_and_fields() {
        let out = render_notification_detail(&sample(), false);
        assert!(out.starts_with("Discord"), "name is the title: {out}");
        assert!(out.contains("id 4"));
        assert!(out.contains("On Grab"));
        assert!(out.contains("On Download"));
        assert!(out.contains("On Upgrade"));
        assert!(out.contains("Yes"));
        assert!(out.contains("No"));
        assert!(out.contains("Fields"));
        assert!(out.contains("Username"));
        assert!(out.contains("sonarr-bot"));
    }

    #[test]
    fn detail_omits_fields_heading_when_no_fields() {
        let mut n = sample();
        n.fields = Some(vec![]);
        let out = render_notification_detail(&n, false);
        assert!(!out.contains("Fields"), "no Fields heading: {out}");
    }

    #[test]
    fn detail_falls_back_to_notification_id_when_name_empty() {
        let mut n = sample();
        n.name = None;
        let out = render_notification_detail(&n, false);
        assert!(
            out.starts_with("notification 4"),
            "id fallback title: {out}"
        );
    }

    #[test]
    fn detail_color_toggles_ansi() {
        assert!(render_notification_detail(&sample(), true).contains('\u{1b}'));
        assert!(!render_notification_detail(&sample(), false).contains('\u{1b}'));
    }
}
