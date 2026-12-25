//! Validated ids for the resources Sonarr addresses by id.
//!
//! Stored records always have a positive id, and ids inside lists must be
//! positive. Sonarr writes `0` in a field that points at another record when it
//! points at none, such as the `episodeFileId` of an episode without a file; a
//! [`LinkedId`] keeps that `0`. A record's own `id`, which Sonarr leaves out
//! when it is `0`, and the ids of a request read `0` as absent.
//!
//! An `i32` is not an id:
//!
//! ```compile_fail,E0308
//! let id: sonarr_core::models::SeriesId = 7;
//! ```
//!
//! and an id cannot be built around one without the positivity check:
//!
//! ```compile_fail,E0423
//! let id = sonarr_core::models::SeriesId(-1);
//! ```

use std::fmt;

use serde::de::value::I32Deserializer;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Reads an optional id field, treating `null` and `0` as absent.
pub(crate) fn deserialize_optional_id<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    match Option::<i32>::deserialize(deserializer)? {
        None | Some(0) => Ok(None),
        Some(value) => T::deserialize(I32Deserializer::<D::Error>::new(value)).map(Some),
    }
}

/// An id field that points at another record, or at none.
///
/// Sonarr writes `0` for "none". This keeps it apart from a field Sonarr left
/// out, which is a `None` around the `LinkedId`, so the field serializes back as
/// it was received. Use [`id`](Self::id) for the record's id, if there is one.
///
/// # Examples
///
/// ```
/// use sonarr_core::models::{EpisodeFileId, EpisodeResource, LinkedId};
///
/// let episode: EpisodeResource = serde_json::from_str(r#"{"episodeFileId":0}"#)?;
/// assert_eq!(episode.episode_file_id, Some(LinkedId::Unset));
/// assert_eq!(episode.episode_file_id.and_then(LinkedId::id), None);
/// assert_eq!(serde_json::to_string(&episode)?, r#"{"episodeFileId":0}"#);
///
/// let id = EpisodeFileId::try_from(7)?;
/// assert_eq!(LinkedId::from(id).id(), Some(id));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum LinkedId<T> {
    /// No record: Sonarr's `0`.
    #[default]
    Unset,
    /// The record with this id.
    Id(T),
}

impl<T> LinkedId<T> {
    /// The id of the record, or `None` when the field points at none.
    #[must_use]
    pub fn id(self) -> Option<T> {
        match self {
            Self::Unset => None,
            Self::Id(id) => Some(id),
        }
    }
}

impl<T> From<T> for LinkedId<T> {
    fn from(id: T) -> Self {
        Self::Id(id)
    }
}

/// The id as Sonarr writes it, `0` for none.
impl<T: fmt::Display> fmt::Display for LinkedId<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unset => f.pad("0"),
            Self::Id(id) => id.fmt(f),
        }
    }
}

impl<T: Serialize> Serialize for LinkedId<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Unset => serializer.serialize_i32(0),
            Self::Id(id) => id.serialize(serializer),
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for LinkedId<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match i32::deserialize(deserializer)? {
            0 => Ok(Self::Unset),
            value => T::deserialize(I32Deserializer::<D::Error>::new(value)).map(Self::Id),
        }
    }
}

#[cfg(feature = "schema")]
impl<T> schemars::JsonSchema for LinkedId<T> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "LinkedId".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({"type": "integer", "format": "int32", "minimum": 0})
    }
}

macro_rules! define_id {
    ($(#[$meta:meta])* $name:ident => $field:literal) => {
        $(#[$meta])*
        ///
        /// Always positive: [`TryFrom<i32>`], [`FromStr`](std::str::FromStr)
        /// and deserialization refuse zero and negative values.
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
        #[serde(transparent)]
        #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
        #[cfg_attr(feature = "schema", schemars(inline))]
        pub struct $name(#[cfg_attr(feature = "schema", schemars(range(min = 1)))] i32);

        impl $name {
            /// The id as Sonarr writes it.
            ///
            /// # Examples
            ///
            /// ```
            #[doc = concat!("use sonarr_core::models::", stringify!($name), ";")]
            ///
            #[doc = concat!("let id = ", stringify!($name), "::try_from(7)?;")]
            /// assert_eq!(id.get(), 7);
            #[doc = concat!("assert_eq!(\"7\".parse::<", stringify!($name), ">()?, id);")]
            #[doc = concat!("assert!(", stringify!($name), "::try_from(0).is_err());")]
            /// # Ok::<(), sonarr_core::Error>(())
            /// ```
            #[must_use]
            pub const fn get(self) -> i32 {
                self.0
            }
        }

        impl ::std::convert::TryFrom<i32> for $name {
            type Error = $crate::Error;

            fn try_from(value: i32) -> ::std::result::Result<Self, Self::Error> {
                if value < 1 {
                    return Err($crate::Error::invalid_input(
                        $field,
                        concat!($field, " must be a positive integer"),
                    ));
                }
                Ok(Self(value))
            }
        }

        impl ::std::convert::From<$name> for i32 {
            fn from(id: $name) -> Self {
                id.0
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                self.0.fmt(f)
            }
        }

        impl ::std::str::FromStr for $name {
            type Err = $crate::Error;

            fn from_str(value: &str) -> ::std::result::Result<Self, Self::Err> {
                let value = value.trim().parse::<i32>().map_err(|_| {
                    $crate::Error::invalid_input(
                        $field,
                        concat!($field, " must be a positive integer"),
                    )
                })?;
                Self::try_from(value)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> ::std::result::Result<Self, D::Error> {
                let value = i32::deserialize(deserializer)?;
                Self::try_from(value).map_err(serde::de::Error::custom)
            }
        }

        #[cfg(feature = "clap")]
        impl clap::builder::ValueParserFactory for $name {
            type Parser = fn(&str) -> ::std::result::Result<Self, String>;

            fn value_parser() -> Self::Parser {
                |value| {
                    value
                        .parse::<i32>()
                        .ok()
                        .and_then(|value| Self::try_from(value).ok())
                        .ok_or_else(|| String::from("must be a positive integer"))
                }
            }
        }
    };
}

define_id!(
    /// Id of a series.
    SeriesId => "series_id"
);
define_id!(
    /// Id of an episode.
    EpisodeId => "episode_id"
);
define_id!(
    /// Id of an episode file.
    EpisodeFileId => "episode_file_id"
);
define_id!(
    /// Id of a quality profile.
    QualityProfileId => "quality_profile_id"
);
define_id!(
    /// Id of a language profile.
    LanguageProfileId => "language_profile_id"
);
define_id!(
    /// Id of a quality definition.
    QualityDefinitionId => "quality_definition_id"
);
define_id!(
    /// Id of a delay profile.
    DelayProfileId => "delay_profile_id"
);
define_id!(
    /// Id of a release profile.
    ReleaseProfileId => "release_profile_id"
);
define_id!(
    /// Id of a root folder.
    RootFolderId => "root_folder_id"
);
define_id!(
    /// Id of a tag.
    TagId => "tag_id"
);
define_id!(
    /// Id of a custom format.
    CustomFormatId => "custom_format_id"
);
define_id!(
    /// Id of an auto-tagging rule.
    AutoTaggingId => "auto_tagging_id"
);
define_id!(
    /// Id of an import list exclusion.
    ImportListExclusionId => "import_list_exclusion_id"
);
define_id!(
    /// Id of a remote path mapping.
    RemotePathMappingId => "remote_path_mapping_id"
);
define_id!(
    /// Id of a queued or finished command.
    CommandId => "command_id"
);
define_id!(
    /// Id of a download queue item.
    QueueItemId => "queue_item_id"
);
define_id!(
    /// Id of a history record.
    HistoryId => "history_id"
);
define_id!(
    /// Id of a blocklist entry.
    BlocklistId => "blocklist_id"
);
define_id!(
    /// Id of a backup.
    BackupId => "backup_id"
);
define_id!(
    /// Id of a scheduled task.
    TaskId => "task_id"
);
define_id!(
    /// Id of an indexer.
    IndexerId => "indexer_id"
);
define_id!(
    /// Id of a download client.
    DownloadClientId => "download_client_id"
);
define_id!(
    /// Id of an import list.
    ImportListId => "import_list_id"
);
define_id!(
    /// Id of a notification (connection).
    NotificationId => "notification_id"
);
define_id!(
    /// Id of a metadata consumer.
    MetadataId => "metadata_id"
);
define_id!(
    /// TVDB id of a series, as metadata lookups and import lists name it.
    TvdbId => "tvdb_id"
);
