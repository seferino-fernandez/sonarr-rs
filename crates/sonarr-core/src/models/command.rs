//! The body of a command, embedded in [`CommandResource`](crate::models::CommandResource).

use crate::models;
use serde::{Deserialize, Serialize};

/// Options and state shared by all Sonarr commands.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Command {
    /// Send progress updates to the client that queued the command.
    pub send_updates_to_client: Option<bool>,
    /// Update the associated scheduled task's last execution time.
    pub update_scheduled_task: Option<bool>,
    /// The message shown when the command completes.
    pub completion_message: Option<String>,
    /// Whether the command needs access to the disk.
    pub requires_disk_access: Option<bool>,
    /// Whether the command must run exclusively of other commands.
    pub is_exclusive: Option<bool>,
    /// Whether the command is expected to run for an extended period.
    pub is_long_running: Option<bool>,
    /// The command's name.
    pub name: Option<String>,
    /// When the command last executed.
    pub last_execution_time: Option<jiff::Timestamp>,
    /// When the command last started.
    pub last_start_time: Option<jiff::Timestamp>,
    /// What triggered the command.
    pub trigger: Option<models::CommandTrigger>,
    /// Suppress status messages for this command.
    pub suppress_messages: Option<bool>,
    /// The user agent of the client that queued the command.
    pub client_user_agent: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
