//! The response to `POST /api/v3/system/restart`.

use crate::models;
use serde::{Deserialize, Serialize};

/// Sonarr's answer to a restart request.
///
/// Sonarr's API spec gives this response no schema; the model follows
/// the body `SystemController` returns.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemRestartResource {
    /// Whether Sonarr accepted the request and is restarting. Sonarr
    /// schedules the restart and answers before it begins.
    pub restarting: Option<bool>,
    /// Server fields this model doesn't type, kept rather than dropped.
    /// Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
