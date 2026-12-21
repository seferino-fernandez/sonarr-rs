//! Delay profiles controlling how long Sonarr waits before grabbing a release.

use crate::models;
use serde::{Deserialize, Serialize};

/// A delay profile controlling how long Sonarr waits before grabbing a
/// usenet or torrent release, for series tagged with its
/// [`tags`](Self::tags).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DelayProfileResource {
    /// Sonarr's database id for the profile.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::DelayProfileId>,
    /// Allow grabbing usenet releases.
    pub enable_usenet: Option<bool>,
    /// Allow grabbing torrent releases.
    pub enable_torrent: Option<bool>,
    /// The protocol preferred when both are available.
    pub preferred_protocol: Option<models::DownloadProtocol>,
    /// How long to wait before grabbing a usenet release, in minutes.
    pub usenet_delay: Option<i32>,
    /// How long to wait before grabbing a torrent release, in minutes.
    pub torrent_delay: Option<i32>,
    /// Skip the delay if a release is already the highest available quality.
    pub bypass_if_highest_quality: Option<bool>,
    /// Skip the delay if a release's custom format score is above
    /// [`minimum_custom_format_score`](Self::minimum_custom_format_score).
    pub bypass_if_above_custom_format_score: Option<bool>,
    /// The custom format score threshold used by
    /// [`bypass_if_above_custom_format_score`](Self::bypass_if_above_custom_format_score).
    pub minimum_custom_format_score: Option<i32>,
    /// The profile's position relative to other profiles.
    pub order: Option<i32>,
    /// Ids of the tags series must have for this profile to apply.
    pub tags: Option<Vec<models::TagId>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
