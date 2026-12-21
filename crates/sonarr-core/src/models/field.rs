//! A single configurable field on a provider (indexer, download client,
//! import list, notification, and similar dynamic settings forms).

use crate::models;
use serde::{Deserialize, Serialize};

/// One configurable field in a provider's dynamic settings form.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    /// The field's display order within the form.
    pub order: Option<i32>,
    /// The field's programmatic name.
    pub name: Option<String>,
    /// The field's display label.
    pub label: Option<String>,
    /// The field's unit label.
    pub unit: Option<String>,
    /// Help text shown alongside the field.
    pub help_text: Option<String>,
    /// A warning shown alongside the field.
    pub help_text_warning: Option<String>,
    /// A link to further documentation about the field.
    pub help_link: Option<String>,
    /// The field's current value.
    pub value: Option<serde_json::Value>,
    /// The field's input type (for example a textbox, checkbox, or select
    /// list).
    pub r#type: Option<String>,
    /// Whether the field is only shown under advanced settings.
    pub advanced: Option<bool>,
    /// The choices available when the field is a select list.
    pub select_options: Option<Vec<models::SelectOption>>,
    /// The action Sonarr calls to fetch this field's select options
    /// dynamically.
    pub select_options_provider_action: Option<String>,
    /// The settings section the field belongs to.
    pub section: Option<String>,
    /// Whether and how the field is hidden from the settings form.
    pub hidden: Option<String>,
    /// How sensitive the field's value is, controlling whether it is masked
    /// in the UI.
    pub privacy: Option<models::PrivacyLevel>,
    /// Placeholder text shown when the field is empty.
    pub placeholder: Option<String>,
    /// Whether the field accepts fractional numeric values.
    pub is_float: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
