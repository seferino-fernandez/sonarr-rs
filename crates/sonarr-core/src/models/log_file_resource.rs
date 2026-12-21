//! A Sonarr log file available for download.

use crate::models;
use serde::{Deserialize, Serialize};

/// A Sonarr log file available for download.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogFileResource {
    /// Sonarr's database id for the log file.
    pub id: Option<i32>,
    /// The log file's name.
    pub filename: Option<String>,
    /// When the log file was last written to.
    pub last_write_time: Option<jiff::Timestamp>,
    /// A link to the log file's contents.
    pub contents_url: Option<String>,
    /// A link to download the log file.
    pub download_url: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
