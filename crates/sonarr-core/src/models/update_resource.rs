//! A single entry in Sonarr's update history.

use crate::models;
use serde::{Deserialize, Serialize};

/// A Sonarr release: its version, changelog, and installation state.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateResource {
    /// Sonarr's database id for the update entry.
    pub id: Option<i32>,
    /// The update's version.
    pub version: Option<String>,
    /// The update branch this release belongs to.
    pub branch: Option<String>,
    /// When the update was released.
    pub release_date: Option<jiff::Timestamp>,
    /// The update package's file name.
    pub file_name: Option<String>,
    /// The URL to download the update package.
    pub url: Option<String>,
    /// Whether this update is currently installed.
    pub installed: Option<bool>,
    /// When this update was installed, if it has been.
    pub installed_on: Option<jiff::Timestamp>,
    /// Whether this update can be installed.
    pub installable: Option<bool>,
    /// Whether this is the latest available update.
    pub latest: Option<bool>,
    /// The update's changelog.
    pub changes: Option<models::UpdateChanges>,
    /// A hash of the update package, used to verify its integrity.
    pub hash: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
