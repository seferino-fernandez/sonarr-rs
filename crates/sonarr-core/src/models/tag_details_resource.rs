//! A tag and everything it is currently attached to.

use crate::models;
use serde::{Deserialize, Serialize};

/// A tag together with the ids of every entity it is applied to.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagDetailsResource {
    /// Sonarr's database id for the tag.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::TagId>,
    /// The tag's label.
    pub label: Option<String>,
    /// Ids of the delay profiles this tag is applied to.
    pub delay_profile_ids: Option<Vec<models::DelayProfileId>>,
    /// Ids of the import lists this tag is applied to.
    pub import_list_ids: Option<Vec<models::ImportListId>>,
    /// Ids of the notifications this tag is applied to.
    pub notification_ids: Option<Vec<models::NotificationId>>,
    /// Ids of the release profiles this tag restricts.
    pub restriction_ids: Option<Vec<models::ReleaseProfileId>>,
    /// Ids of the indexers this tag is applied to.
    pub indexer_ids: Option<Vec<models::IndexerId>>,
    /// Ids of the download clients this tag is applied to.
    pub download_client_ids: Option<Vec<models::DownloadClientId>>,
    /// Ids of the auto-tagging specifications this tag is applied by.
    pub auto_tag_ids: Option<Vec<models::AutoTaggingId>>,
    /// Ids of the series this tag is applied to.
    pub series_ids: Option<Vec<models::SeriesId>>,
    /// Ids of release profiles that exclude this tag.
    pub excluded_release_profile_ids: Option<Vec<models::ReleaseProfileId>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}
