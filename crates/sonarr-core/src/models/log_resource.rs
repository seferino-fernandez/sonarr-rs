//! A single logged event.

use crate::models;
use serde::{Deserialize, Serialize};

/// A single logged event.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogResource {
    /// Sonarr's database id for the log entry.
    pub id: Option<i32>,
    /// When the entry was logged.
    pub time: Option<jiff::Timestamp>,
    /// The exception message, if the entry was logged for an error.
    pub exception: Option<String>,
    /// The exception's type name, if the entry was logged for an error.
    pub exception_type: Option<String>,
    /// The entry's severity level.
    pub level: Option<String>,
    /// The logger that produced the entry.
    pub logger: Option<String>,
    /// The log message.
    pub message: Option<String>,
    /// The method that produced the entry.
    pub method: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
