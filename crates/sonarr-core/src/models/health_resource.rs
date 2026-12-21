//! A Sonarr system health check result.

use crate::models;
use serde::{Deserialize, Serialize};

/// A single result from Sonarr's system health checks.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthResource {
    /// Sonarr's database id for the health check result.
    pub id: Option<i32>,
    /// The subsystem the check ran against.
    pub source: Option<String>,
    /// The check's severity.
    pub r#type: Option<models::HealthCheckResult>,
    /// A human-readable description of the check's result.
    pub message: Option<String>,
    /// A link to the wiki page describing this check.
    pub wiki_url: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
