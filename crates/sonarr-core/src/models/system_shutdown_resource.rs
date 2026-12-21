//! The response to `POST /api/v3/system/shutdown`.

use crate::models;
use serde::{Deserialize, Serialize};

/// Sonarr's answer to a shutdown request.
///
/// Sonarr's API spec gives this response no schema; the model follows
/// the body `SystemController` returns.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemShutdownResource {
    /// Whether Sonarr accepted the request and is shutting down. Sonarr
    /// schedules the shutdown and answers before it begins.
    pub shutting_down: Option<bool>,
    /// Server fields this model doesn't type, kept rather than dropped.
    /// Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
