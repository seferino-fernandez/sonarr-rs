//! A release profile: required/ignored terms and preferred words for
//! filtering releases.

use crate::models;
use serde::{Deserialize, Serialize};

/// A release profile applied when evaluating releases for an indexer.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseProfileResource {
    /// Sonarr's database id for the release profile.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::ReleaseProfileId>,
    /// The release profile's display name.
    pub name: Option<String>,
    /// Whether the release profile is enabled.
    pub enabled: Option<bool>,
    /// Terms a release must contain to be accepted, as an opaque JSON value.
    pub required: Option<serde_json::Value>,
    /// Terms that cause a release to be rejected, as an opaque JSON value.
    pub ignored: Option<serde_json::Value>,
    /// Id of the indexer this release profile applies to.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub indexer_id: Option<models::IndexerId>,
    /// Tag ids this release profile is restricted to.
    pub tags: Option<Vec<models::TagId>>,
    /// Tag ids this release profile does not apply to.
    pub excluded_tags: Option<Vec<models::TagId>>,
    /// Whether the profile restricts releases by their episodes' air date.
    pub air_date_restriction: Option<bool>,
    /// The grace period applied to the air date restriction.
    pub air_date_grace_period: Option<i32>,
    /// Whether season packs are allowed before all of the season's episodes
    /// have aired.
    pub allow_season_pack_without_all_episodes_aired: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
