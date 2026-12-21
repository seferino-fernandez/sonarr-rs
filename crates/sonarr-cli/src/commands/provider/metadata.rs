//! Metadata command data.
use super::macros::{provider_command, provider_data};
use super::{CliProvider, Input, Operation, ProviderCommand};
use crate::output::OutputFormat;
use crate::output::detail::DetailView;
use crate::output::{flag, flat, opt};
use clap::Subcommand;
use sonarr_core::client::providers::Metadata;
use std::convert::Infallible;

provider_command!(
    MetadataCommand,
    Metadata,
    [" `metadata` subcommands."],
    [" List configured metadata providers."],
    [" Show one metadata provider by id (secret fields redacted)."],
    " Metadata provider id.",
    [" List available metadata provider implementations; filter for one full template."],
    [
        " Create a metadata provider from a JSON file (or `-` for stdin).",
        "",
        " Build the JSON from `sonarr metadata schema --implementation <X> --output json`",
        " and fill in the real secret values: a field still holding `********` is",
        " rejected before any request."
    ],
    [
        " Replace a metadata provider from JSON (must include its id); file or `-` for stdin.",
        "",
        " Edit the output of `sonarr metadata get --id <ID> --output json` and leave",
        " `********` in place to keep the stored secret."
    ],
    [" Test an existing metadata provider's configuration by id."],
    [" Test every configured metadata provider."],
    [" Delete a metadata provider by id."]
);

impl CliProvider for Metadata {
    provider_data!(
        Infallible,
        "metadata",
        "Metadata",
        "metadata",
        "No metadata providers configured."
    );
    const SUMMARY_HEADERS: &'static [&'static str] = &["ID", "Name", "Implementation", "Enabled"];
    const SCHEMA_HEADERS: &'static [&'static str] = &["Implementation", "Config Contract"];
    fn summary_row(m: &Self::Resource, mode: OutputFormat) -> Vec<String> {
        vec![
            opt(m.id.as_ref()),
            flat(m.name.as_ref()),
            flat(m.implementation.as_ref()),
            flag(m.enable.as_ref(), mode.is_table()),
        ]
    }
    fn schema_row(m: &Self::Resource, _mode: OutputFormat) -> Vec<String> {
        vec![
            flat(m.implementation.as_ref()),
            flat(m.config_contract.as_ref()),
        ]
    }
    fn decorate(m: &Self::Resource, view: &mut DetailView) {
        if let Some(enabled) = m.enable {
            view.badge(if enabled { "Enabled" } else { "Disabled" });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonarr_core::models::MetadataResource;

    #[test]
    fn detail_uses_name_or_id_and_enable_badge() {
        let mut metadata: MetadataResource = serde_json::from_value(serde_json::json!({
            "id": 1,
            "name": "Kodi (XBMC) / Emby",
            "enable": true,
            "implementation": "XbmcMetadata",
            "fields": [{"name": "seriesMetadata", "label": "Series Metadata", "value": true}]
        }))
        .unwrap();
        let detail = crate::commands::provider::render::render_detail::<Metadata>(&metadata, false);
        assert!(detail.starts_with("Kodi (XBMC) / Emby"));
        assert!(detail.contains("id 1"));
        assert!(detail.contains("XbmcMetadata"));
        assert!(detail.contains("Enabled"));
        assert!(detail.contains("Fields"));
        metadata.name = None;
        metadata.enable = Some(false);
        let unnamed_detail =
            crate::commands::provider::render::render_detail::<Metadata>(&metadata, false);
        assert!(unnamed_detail.starts_with("metadata 1"));
        assert!(unnamed_detail.contains("Disabled"));
    }
}
