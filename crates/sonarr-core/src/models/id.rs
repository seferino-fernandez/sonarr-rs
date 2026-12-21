//! Validated ids for the resources Sonarr addresses by id.
//!
//! Stored records always have a positive id. Sonarr writes `0` for "none" or
//! "not saved yet" in optional id fields, so those fields read `0` as absent;
//! ids inside lists must be positive.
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

use serde::{Deserialize, Deserializer, Serialize};

/// Reads an optional id field, treating `null` and `0` as absent.
pub(crate) fn deserialize_optional_id<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    match Option::<i32>::deserialize(deserializer)? {
        None | Some(0) => Ok(None),
        Some(value) => {
            T::deserialize(serde::de::value::I32Deserializer::<D::Error>::new(value)).map(Some)
        }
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
