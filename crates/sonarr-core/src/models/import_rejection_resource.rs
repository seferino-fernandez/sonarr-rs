//! Why a manual import candidate was rejected.

use crate::models;
use serde::{Deserialize, Serialize};

/// Why a manual import candidate was rejected.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRejectionResource {
    /// A human-readable explanation of the rejection.
    pub reason: Option<String>,
    /// Whether the rejection is permanent or temporary.
    pub r#type: Option<models::RejectionType>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
