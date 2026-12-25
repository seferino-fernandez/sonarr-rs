//! The indexer's side of a release found by a search (Sonarr v5).

use crate::models;
use serde::{Deserialize, Serialize};

/// What the indexer reported about a release, part of a v5
/// [`ReleaseResource`](crate::models::v5::ReleaseResource).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseInfoResource {
    /// The release's unique identifier from the indexer.
    pub guid: Option<String>,
    /// The release's age, in days since it was published.
    pub age: Option<i32>,
    /// The release's age, in hours since it was published.
    #[serde(serialize_with = "models::serialize_decimal")]
    pub age_hours: Option<f64>,
    /// The release's age, in minutes since it was published.
    #[serde(serialize_with = "models::serialize_decimal")]
    pub age_minutes: Option<f64>,
    /// The release's size, in bytes.
    pub size: Option<i64>,
    /// Id of the indexer that returned this release.
    pub indexer_id: Option<models::LinkedId<models::IndexerId>>,
    /// The indexer's display name.
    pub indexer: Option<String>,
    /// The release's title, as reported by the indexer.
    pub title: Option<String>,
    /// The series' TVDB id.
    pub tvdb_id: Option<i32>,
    /// The series' `TVRage` id.
    pub tv_rage_id: Option<i32>,
    /// The series' `IMDb` id.
    pub imdb_id: Option<String>,
    /// When the release was published.
    pub publish_date: Option<jiff::Timestamp>,
    /// A URL to the indexer's comment page for the release.
    pub comment_url: Option<String>,
    /// The URL Sonarr downloads the release from.
    pub download_url: Option<String>,
    /// A URL to the indexer's information page for the release.
    pub info_url: Option<String>,
    /// The release's magnet URL, for torrent protocols.
    pub magnet_url: Option<String>,
    /// The release's torrent info hash.
    pub info_hash: Option<String>,
    /// The number of torrent seeders, if known.
    pub seeders: Option<i32>,
    /// The number of torrent leechers, if known.
    pub leechers: Option<i32>,
    /// The protocol used to download the release.
    pub protocol: Option<models::DownloadProtocol>,
    /// Bitmask of the indexer flags attached to this release.
    pub indexer_flags: Option<i32>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
