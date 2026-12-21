//! Sonarr's UI display settings.

use crate::models;
use serde::{Deserialize, Serialize};

/// Sonarr's UI display settings: calendar, dates, theme, and language.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiConfigResource {
    /// Sonarr's database id for the UI config.
    pub id: Option<i32>,
    /// The first day of the week shown on the calendar (0 for Sunday, 1
    /// for Monday).
    pub first_day_of_week: Option<i32>,
    /// The format used for calendar week column headers.
    pub calendar_week_column_header: Option<String>,
    /// The short date display format.
    pub short_date_format: Option<String>,
    /// The long date display format.
    pub long_date_format: Option<String>,
    /// The time display format.
    pub time_format: Option<String>,
    /// Whether dates are shown relative to today (e.g. "yesterday").
    pub show_relative_dates: Option<bool>,
    /// Whether color-impaired mode is enabled.
    pub enable_color_impaired_mode: Option<bool>,
    /// The UI theme's name.
    pub theme: Option<String>,
    /// Id of the UI's display language.
    pub ui_language: Option<i32>,
    /// The time zone the UI displays dates and times in.
    pub time_zone: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
