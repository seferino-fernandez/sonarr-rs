//! A scheduled background task Sonarr runs periodically.

use crate::models;
use serde::{Deserialize, Serialize};

/// A scheduled background task and its run history.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskResource {
    /// Sonarr's database id for the task.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::TaskId>,
    /// The task's display name.
    pub name: Option<String>,
    /// The task's programmatic name.
    pub task_name: Option<String>,
    /// How often the task runs, in minutes.
    pub interval: Option<i32>,
    /// When the task last ran.
    pub last_execution: Option<jiff::Timestamp>,
    /// When the task's last run started.
    pub last_start_time: Option<jiff::Timestamp>,
    /// When the task is next scheduled to run.
    pub next_execution: Option<jiff::Timestamp>,
    /// How long the task's last run took, as a formatted duration string.
    pub last_duration: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
