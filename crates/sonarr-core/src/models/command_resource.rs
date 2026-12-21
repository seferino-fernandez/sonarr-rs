//! Queued and executed Sonarr commands.

use crate::models;
use serde::{Deserialize, Serialize};

/// A command Sonarr has queued or executed, and its current state.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandResource {
    /// Sonarr's database id for the command.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::CommandId>,
    /// The command's name.
    pub name: Option<String>,
    /// The underlying command implementation's name.
    pub command_name: Option<String>,
    /// The command's current status message.
    pub message: Option<String>,
    /// The command's options and shared state.
    pub body: Option<models::Command>,
    /// The command's queue priority.
    pub priority: Option<models::CommandPriority>,
    /// The command's lifecycle status.
    pub status: Option<models::CommandStatus>,
    /// The command's outcome once it has finished.
    pub result: Option<models::CommandResult>,
    /// When the command was queued.
    pub queued: Option<jiff::Timestamp>,
    /// When the command started executing.
    pub started: Option<jiff::Timestamp>,
    /// When the command finished executing.
    pub ended: Option<jiff::Timestamp>,
    /// How long the command ran, formatted as a duration string.
    pub duration: Option<String>,
    /// The exception message if the command failed.
    pub exception: Option<String>,
    /// What triggered the command.
    pub trigger: Option<models::CommandTrigger>,
    /// The user agent of the client that queued the command.
    pub client_user_agent: Option<String>,
    /// When the command's status last changed.
    pub state_change_time: Option<jiff::Timestamp>,
    /// Send progress updates to the client that queued the command.
    pub send_updates_to_client: Option<bool>,
    /// Update the associated scheduled task's last execution time.
    pub update_scheduled_task: Option<bool>,
    /// When the command last executed.
    pub last_execution_time: Option<jiff::Timestamp>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
