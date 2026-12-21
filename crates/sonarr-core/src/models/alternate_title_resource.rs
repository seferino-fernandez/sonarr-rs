//! Alternate titles known for a series (e.g. scene or foreign titles).

use crate::models;
use serde::{Deserialize, Serialize};

/// An alternate title for a series.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlternateTitleResource {
    /// The alternate title text.
    pub title: Option<String>,
    /// The season this alternate title applies to.
    pub season_number: Option<i32>,
    /// The season number used in scene-released file names for this title.
    pub scene_season_number: Option<i32>,
    /// Where this alternate title came from.
    pub scene_origin: Option<String>,
    /// A comment about this alternate title.
    pub comment: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
