//! Compact records list tools return unless asked for `verbose` ones, one per
//! catalogue [`View`](crate::View).
//!
//! A summary keeps the fields its view shows, under the record's own keys,
//! so a caller can switch to `verbose: true` without relearning the shape.
//! Its schema is the output schema of every tool returning that record.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Serialize;
use sonarr_core::models::{
    self, DownloadClientResource, ImportListResource, IndexerResource, MetadataResource,
    NotificationResource,
};

/// The schema of a [`jiff::Timestamp`] field: an RFC 3339 `date-time`
/// string, inlined where it is used.
struct DateTimeSchema;

impl JsonSchema for DateTimeSchema {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "DateTime".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "format": "date-time"
        })
    }
}

/// Declares a summary of a model: the model's optional fields its view
/// shows, serialized under the model's keys and left out when absent, and
/// the conversion that moves them out of the model.
macro_rules! summary {
    (
        $name:ident($view:ident) from $model:ty {
            $($(#[$meta:meta])* $field:ident: $ty:ty),+ $(,)?
        }
    ) => {
        #[doc = concat!(
            "A compact record: the fields of the [`",
            stringify!($view),
            "`](crate::views::",
            stringify!($view),
            ") view."
        )]
        #[derive(Debug, Default, Serialize, JsonSchema)]
        #[serde(rename_all = "camelCase")]
        pub struct $name {
            $(
                $(#[$meta])*
                #[serde(skip_serializing_if = "Option::is_none")]
                pub $field: Option<$ty>,
            )+
        }

        impl From<$model> for $name {
            fn from(record: $model) -> Self {
                Self {
                    $($field: record.$field,)+
                }
            }
        }
    };
}

/// A compact provider of any kind: the fields of the
/// [`PROVIDERS`](crate::views::PROVIDERS) view.
#[derive(Debug, Default, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSummary {
    /// Sonarr's database id for the provider.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<i32>,
    /// The provider's display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The implementation the provider uses.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub implementation: Option<String>,
    /// Ids of the tags that scope the provider.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<models::TagId>>,
}

/// A compact provider template: the fields of the
/// [`PROVIDER_SCHEMA`](crate::views::PROVIDER_SCHEMA) view.
#[derive(Debug, Default, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSchemaSummary {
    /// The implementation to pass back for its full template.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub implementation: Option<String>,
    /// The implementation's display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub implementation_name: Option<String>,
    /// The settings contract the implementation's fields follow.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config_contract: Option<String>,
}

macro_rules! provider_summaries {
    ($($resource:ty),+ $(,)?) => {$(
        impl From<$resource> for ProviderSummary {
            fn from(record: $resource) -> Self {
                Self {
                    id: record.id.map(Into::into),
                    name: record.name,
                    implementation: record.implementation,
                    tags: record.tags,
                }
            }
        }

        impl From<$resource> for ProviderSchemaSummary {
            fn from(record: $resource) -> Self {
                Self {
                    implementation: record.implementation,
                    implementation_name: record.implementation_name,
                    config_contract: record.config_contract,
                }
            }
        }
    )+};
}

provider_summaries!(
    IndexerResource,
    DownloadClientResource,
    ImportListResource,
    NotificationResource,
    MetadataResource,
);

/// The result of testing one provider, as a schema: the fields of the
/// [`PROVIDER_TEST`](crate::views::PROVIDER_TEST) view.
#[derive(Debug, Default, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProviderTestSummary {
    /// Whether the provider passed its test.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_valid: Option<bool>,
    /// Why the test failed, field by field.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "serde_json::Value")]
    pub validation_failures: Option<serde_json::Value>,
}

/// The result of testing one of every provider of a kind, as a schema: the
/// fields of the
/// [`PROVIDER_TEST_ALL`](crate::views::PROVIDER_TEST_ALL) view.
#[derive(Debug, Default, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProviderTestAllSummary {
    /// Sonarr's database id for the provider.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<i32>,
    /// The provider's display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Whether the provider passed its test.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_valid: Option<bool>,
    /// Why the test failed, field by field.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "serde_json::Value")]
    pub validation_failures: Option<serde_json::Value>,
}

summary! {
    SeriesSummary(SERIES) from models::SeriesResource {
        /// Sonarr's database id for the series.
        id: models::SeriesId,
        /// The series' title.
        title: String,
        /// The year the series first aired.
        year: i32,
        /// Whether the series is continuing, ended, or upcoming.
        status: models::SeriesStatusType,
        /// Whether the series is monitored for downloading.
        monitored: bool,
        /// The series' TVDB id.
        tvdb_id: i32,
        /// The series' filesystem path.
        path: String,
    }
}

summary! {
    SeasonSummary(SEASON) from models::SeasonResource {
        /// The season's number (0 for specials).
        season_number: i32,
        /// Whether the season is monitored for downloading.
        monitored: bool,
    }
}

summary! {
    RenamePreviewSummary(RENAME_PREVIEW) from models::RenameEpisodeResource {
        /// Id of the episode file that would be renamed.
        episode_file_id: models::LinkedId<models::EpisodeFileId>,
        /// The season number the episode belongs to.
        season_number: i32,
        /// The episode numbers covered by the file.
        episode_numbers: Vec<i32>,
        /// The file's current path.
        existing_path: String,
        /// The path the file would be renamed to.
        new_path: String,
    }
}

summary! {
    EpisodeSummary(EPISODES) from models::EpisodeResource {
        /// Sonarr's database id for the episode.
        id: models::EpisodeId,
        /// Id of the series the episode belongs to.
        series_id: models::LinkedId<models::SeriesId>,
        /// The season number the episode belongs to.
        season_number: i32,
        /// The episode's number within its season.
        episode_number: i32,
        /// The episode's title.
        title: String,
        /// The episode's air date and time in UTC.
        #[schemars(with = "Option<DateTimeSchema>")]
        air_date_utc: jiff::Timestamp,
        /// Whether the episode has a file.
        has_file: bool,
        /// Whether the episode is monitored for downloading.
        monitored: bool,
    }
}

summary! {
    EpisodeFileSummary(EPISODE_FILES) from models::EpisodeFileResource {
        /// Sonarr's database id for the file.
        id: models::EpisodeFileId,
        /// The season number the file belongs to.
        season_number: i32,
        /// The file's path relative to the series folder.
        relative_path: String,
        /// The file's size, in bytes.
        size: i64,
        /// The release group the file came from.
        release_group: String,
    }
}

summary! {
    QueueSummary(QUEUE_ITEM) from models::QueueResource {
        /// Sonarr's database id for the queue item.
        id: models::QueueItemId,
        /// The download's title.
        title: String,
        /// The download's current status.
        status: models::QueueStatus,
        /// Id of the series the download is for.
        series_id: models::LinkedId<models::SeriesId>,
        /// The download's total size, in bytes.
        #[serde(serialize_with = "models::serialize_decimal")]
        size: f64,
        /// The number of bytes still left to download.
        #[serde(serialize_with = "models::serialize_decimal")]
        sizeleft: f64,
        /// How much time remains, as reported by the download client.
        timeleft: String,
        /// The indexer the download came from.
        indexer: String,
    }
}

summary! {
    QueueStatusSummary(QUEUE_STATUS) from models::QueueStatusResource {
        /// The total number of items in the queue.
        total_count: i32,
        /// The number of items with errors or warnings.
        count: i32,
        /// The number of items with an unknown status.
        unknown_count: i32,
        /// Whether any queue item has an error.
        errors: bool,
        /// Whether any queue item has a warning.
        warnings: bool,
    }
}

summary! {
    HistorySummary(HISTORY) from models::HistoryResource {
        /// Sonarr's database id for the history event.
        id: models::HistoryId,
        /// The kind of history event this record represents.
        event_type: models::EpisodeHistoryEventType,
        /// Id of the series the event relates to.
        series_id: models::LinkedId<models::SeriesId>,
        /// Id of the episode the event relates to.
        episode_id: models::LinkedId<models::EpisodeId>,
        /// The release's title.
        source_title: String,
        /// When the event occurred.
        #[schemars(with = "Option<DateTimeSchema>")]
        date: jiff::Timestamp,
    }
}

summary! {
    BlocklistSummary(BLOCKLIST_PAGE) from models::BlocklistResource {
        /// Sonarr's database id for the blocklist entry.
        id: models::BlocklistId,
        /// Id of the series the blocklisted release was for.
        series_id: models::LinkedId<models::SeriesId>,
        /// The release's title.
        source_title: String,
        /// When the release was blocklisted.
        #[schemars(with = "Option<DateTimeSchema>")]
        date: jiff::Timestamp,
        /// The release's download protocol.
        protocol: models::DownloadProtocol,
        /// The indexer the release came from.
        indexer: String,
    }
}

summary! {
    ReleaseSummary(RELEASES) from models::ReleaseResource {
        /// The release's title, as reported by the indexer.
        title: String,
        /// Id of the indexer that returned this release.
        indexer_id: models::LinkedId<models::IndexerId>,
        /// The protocol used to download the release.
        protocol: models::DownloadProtocol,
        /// The release's size, in bytes.
        size: i64,
        /// The release's age, in hours since it was published.
        #[serde(serialize_with = "models::serialize_decimal")]
        age_hours: f64,
        /// The number of torrent seeders, if known.
        seeders: i32,
        /// Whether the release passed all rejection checks.
        approved: bool,
        /// The release's unique identifier from the indexer.
        guid: String,
    }
}

#[cfg(feature = "v5")]
summary! {
    ReleaseDecisionSummary(RELEASE_DECISIONS) from models::v5::ReleaseResource {
        /// What the indexer reported about the release.
        #[schemars(with = "serde_json::Value")]
        release: models::v5::ReleaseInfoResource,
        /// Sonarr's decision on the release, with any rejection reasons.
        #[schemars(with = "serde_json::Value")]
        decision: models::v5::ReleaseDecisionResource,
        /// The release's total custom format score.
        custom_format_score: i32,
    }
}

summary! {
    ParseSummary(PARSE) from models::ParseResource {
        /// The release title that was parsed.
        title: String,
        /// The metadata parsed from the release title.
        #[schemars(with = "serde_json::Value")]
        parsed_episode_info: models::ParsedEpisodeInfo,
        /// The series the title was matched to.
        #[schemars(with = "serde_json::Value")]
        series: models::SeriesResource,
        /// The languages parsed from the release title.
        #[schemars(with = "serde_json::Value")]
        languages: Vec<models::Language>,
        /// The total custom format score for the release title.
        custom_format_score: i32,
    }
}

summary! {
    ManualImportSummary(MANUAL_IMPORT) from models::ManualImportResource {
        /// Sonarr's database id for the manual import candidate.
        id: i32,
        /// The file's full path on disk.
        path: String,
        /// The episodes Sonarr matched the file to.
        #[schemars(with = "serde_json::Value")]
        episodes: Vec<models::EpisodeResource>,
        /// The file's quality.
        #[schemars(with = "serde_json::Value")]
        quality: models::QualityModel,
        /// The file's languages.
        #[schemars(with = "serde_json::Value")]
        languages: Vec<models::Language>,
        /// The release group parsed from the file name.
        release_group: String,
        /// Reasons the file cannot be imported as-is, if any.
        #[schemars(with = "serde_json::Value")]
        rejections: Vec<models::ImportRejectionResource>,
    }
}

summary! {
    CommandSummary(COMMANDS) from models::CommandResource {
        /// Sonarr's database id for the command.
        id: models::CommandId,
        /// The command's name.
        name: String,
        /// The command's lifecycle status.
        status: models::CommandStatus,
        /// When the command was queued.
        #[schemars(with = "Option<DateTimeSchema>")]
        queued: jiff::Timestamp,
        /// When the command finished executing.
        #[schemars(with = "Option<DateTimeSchema>")]
        ended: jiff::Timestamp,
    }
}

#[cfg(feature = "v5")]
summary! {
    StatisticsSummary(STATISTICS) from models::StatisticsResource {
        /// The number of series counted.
        series_count: i32,
        /// The number of monitored series.
        monitored_series_count: i32,
        /// The number of series whose episodes all have a file.
        completed_series_count: i32,
        /// The number of continuing series.
        continuing_series_count: i32,
        /// The number of ended series.
        ended_series_count: i32,
        /// The number of upcoming series, which have not aired yet.
        upcoming_series_count: i32,
        /// The number of series deleted upstream.
        deleted_series_count: i32,
        /// The number of standard series.
        standard_series_count: i32,
        /// The number of daily series.
        daily_series_count: i32,
        /// The number of anime series.
        anime_series_count: i32,
        /// The number of seasons across the counted series.
        season_count: i32,
        /// The number of seasons whose episodes all have a file.
        completed_season_count: i32,
        /// The total number of episodes, monitored or not.
        total_episode_count: i32,
        /// The number of monitored episodes.
        monitored_episode_count: i32,
        /// The number of episodes that have a file.
        downloaded_episode_count: i32,
        /// The number of aired, monitored episodes without a file.
        missing_episode_count: i32,
        /// The number of episodes that have not aired yet.
        unaired_episode_count: i32,
        /// The number of episode files.
        episode_file_count: i32,
        /// The total size of the episode files on disk, in bytes.
        size_on_disk: i64,
    }
}

summary! {
    QualityProfileSummary(QUALITY_PROFILES) from models::QualityProfileResource {
        /// Sonarr's database id for the quality profile.
        id: models::QualityProfileId,
        /// The profile's display name.
        name: String,
        /// Whether Sonarr upgrades files to a better quality once available.
        upgrade_allowed: bool,
        /// The quality (or group id) at which upgrading stops.
        cutoff: i32,
    }
}

summary! {
    LanguageProfileSummary(LANGUAGE_PROFILES) from models::LanguageProfileResource {
        /// Sonarr's database id for the language profile.
        id: models::LanguageProfileId,
        /// The profile's display name.
        name: String,
        /// Whether Sonarr upgrades episodes toward the cutoff language.
        upgrade_allowed: bool,
    }
}

summary! {
    LanguageSummary(LANGUAGES) from models::LanguageResource {
        /// Sonarr's database id for the language.
        id: i32,
        /// The language's display name.
        name: String,
    }
}

summary! {
    IndexerFlagSummary(INDEXER_FLAGS) from models::IndexerFlagResource {
        /// Sonarr's database id for the flag.
        id: i32,
        /// The flag's display name.
        name: String,
    }
}

summary! {
    QualityDefinitionSummary(QUALITY_DEFINITIONS) from models::QualityDefinitionResource {
        /// Sonarr's database id for the quality definition.
        id: models::QualityDefinitionId,
        /// The quality definition's display title.
        title: String,
        /// The quality's weight, used to order qualities from worst to best.
        weight: i32,
        /// The minimum file size allowed for this quality.
        #[serde(serialize_with = "models::serialize_decimal")]
        min_size: f64,
        /// The maximum file size allowed for this quality.
        #[serde(serialize_with = "models::serialize_decimal")]
        max_size: f64,
        /// The preferred file size for this quality.
        #[serde(serialize_with = "models::serialize_decimal")]
        preferred_size: f64,
    }
}

summary! {
    QualityDefinitionLimitsSummary(QUALITY_DEFINITION_LIMITS) from models::QualityDefinitionLimitsResource {
        /// The lowest value allowed.
        min: i32,
        /// The highest value allowed.
        max: i32,
    }
}

summary! {
    DelayProfileSummary(DELAY_PROFILES) from models::DelayProfileResource {
        /// Sonarr's database id for the profile.
        id: models::DelayProfileId,
        /// The profile's position relative to other profiles.
        order: i32,
        /// The protocol preferred when both are available.
        preferred_protocol: models::DownloadProtocol,
        /// Allow grabbing usenet releases.
        enable_usenet: bool,
        /// Allow grabbing torrent releases.
        enable_torrent: bool,
        /// How long to wait before grabbing a usenet release, in minutes.
        usenet_delay: i32,
        /// How long to wait before grabbing a torrent release, in minutes.
        torrent_delay: i32,
        /// Ids of the tags series must have for this profile to apply.
        tags: Vec<models::TagId>,
    }
}

summary! {
    ReleaseProfileSummary(RELEASE_PROFILES) from models::ReleaseProfileResource {
        /// Sonarr's database id for the release profile.
        id: models::ReleaseProfileId,
        /// The release profile's display name.
        name: String,
        /// Whether the release profile is enabled.
        enabled: bool,
        /// Id of the indexer this release profile applies to.
        indexer_id: models::LinkedId<models::IndexerId>,
        /// Tag ids this release profile is restricted to.
        tags: Vec<models::TagId>,
    }
}

summary! {
    RootFolderSummary(ROOT_FOLDERS) from models::RootFolderResource {
        /// Sonarr's database id for the root folder.
        id: models::RootFolderId,
        /// The root folder's filesystem path.
        path: String,
        /// Whether the root folder is currently accessible.
        accessible: bool,
        /// Free space on the root folder's disk, in bytes.
        free_space: i64,
        /// Total space on the root folder's drive, in bytes.
        total_space: i64,
    }
}

summary! {
    TagSummary(TAGS) from models::TagResource {
        /// Sonarr's database id for the tag.
        id: models::TagId,
        /// The tag's label.
        label: String,
    }
}

summary! {
    TagDetailsSummary(TAG_DETAILS) from models::TagDetailsResource {
        /// Sonarr's database id for the tag.
        id: models::TagId,
        /// The tag's label.
        label: String,
        /// Ids of the series this tag is applied to.
        series_ids: Vec<models::SeriesId>,
        /// Ids of the delay profiles this tag is applied to.
        delay_profile_ids: Vec<models::DelayProfileId>,
        /// Ids of the import lists this tag is applied to.
        import_list_ids: Vec<models::ImportListId>,
        /// Ids of the notifications this tag is applied to.
        notification_ids: Vec<models::NotificationId>,
        /// Ids of the release profiles this tag restricts.
        restriction_ids: Vec<models::ReleaseProfileId>,
        /// Ids of the indexers this tag is applied to.
        indexer_ids: Vec<models::IndexerId>,
        /// Ids of the download clients this tag is applied to.
        download_client_ids: Vec<models::DownloadClientId>,
        /// Ids of the auto-tagging specifications this tag is applied by.
        auto_tag_ids: Vec<models::AutoTaggingId>,
    }
}

summary! {
    CustomFormatSummary(CUSTOM_FORMATS) from models::CustomFormatResource {
        /// Sonarr's database id for the custom format.
        id: models::CustomFormatId,
        /// The custom format's name.
        name: String,
        /// Include this custom format's name when renaming files.
        include_custom_format_when_renaming: bool,
    }
}

summary! {
    AutoTaggingSpecificationSummary(SPECIFICATION_SCHEMA) from models::AutoTaggingSpecificationSchema {
        /// The specification implementation's type name.
        implementation: String,
        /// The implementation's display name.
        implementation_name: String,
    }
}

summary! {
    AutoTaggingSummary(AUTO_TAGGING) from models::AutoTaggingResource {
        /// Sonarr's database id for the rule.
        id: models::AutoTaggingId,
        /// The rule's name.
        name: String,
        /// Remove the tags again once a series stops matching the rule.
        remove_tags_automatically: bool,
        /// Ids of the tags applied to series matching this rule.
        tags: Vec<models::TagId>,
    }
}

summary! {
    ExclusionSummary(EXCLUSIONS) from models::ImportListExclusionResource {
        /// Sonarr's database id for the exclusion.
        id: models::ImportListExclusionId,
        /// The excluded series' `TheTVDB` id.
        tvdb_id: i32,
        /// The excluded series' title.
        title: String,
    }
}

summary! {
    RemotePathMappingSummary(REMOTE_PATH_MAPPINGS) from models::RemotePathMappingResource {
        /// Sonarr's database id for the mapping.
        id: models::RemotePathMappingId,
        /// The download client's host.
        host: String,
        /// The path as reported by the remote download client.
        remote_path: String,
        /// The equivalent local path Sonarr should use instead.
        local_path: String,
    }
}

summary! {
    SystemStatusSummary(SYSTEM_STATUS) from models::SystemResource {
        /// The application's display name.
        app_name: String,
        /// The running Sonarr version.
        version: String,
        /// The update branch Sonarr is tracking.
        branch: String,
        /// The host operating system's name.
        os_name: String,
        /// The host operating system's version.
        os_version: String,
        /// The name of the .NET runtime Sonarr is running on.
        runtime_name: String,
        /// The .NET runtime version Sonarr is running on.
        runtime_version: String,
        /// Which database engine Sonarr is using.
        database_type: models::DatabaseType,
        /// Whether Sonarr is running inside a Docker container.
        is_docker: bool,
        /// When the current Sonarr process started.
        #[schemars(with = "Option<DateTimeSchema>")]
        start_time: jiff::Timestamp,
    }
}

summary! {
    ApiInfoSummary(API_INFO) from models::ApiInfoResource {
        /// The current API version, such as `v3`.
        current: String,
        /// API versions that are still served but deprecated.
        deprecated: Vec<String>,
    }
}

summary! {
    HealthSummary(HEALTH) from models::HealthResource {
        /// The subsystem the check ran against.
        source: String,
        /// A human-readable description of the check's result.
        message: String,
        /// A link to the wiki page describing this check.
        wiki_url: String,
    }
}

summary! {
    DiskSpaceSummary(DISK_SPACE) from models::DiskSpaceResource {
        /// The disk's mount path.
        path: String,
        /// The disk's display label.
        label: String,
        /// Free space on the disk, in bytes.
        free_space: i64,
        /// Total space on the disk, in bytes.
        total_space: i64,
    }
}

summary! {
    RestartSummary(RESTART) from models::SystemRestartResource {
        /// Whether Sonarr accepted the request and is restarting. Sonarr
        /// schedules the restart and answers before it begins.
        restarting: bool,
    }
}

summary! {
    ShutdownSummary(SHUTDOWN) from models::SystemShutdownResource {
        /// Whether Sonarr accepted the request and is shutting down. Sonarr
        /// schedules the shutdown and answers before it begins.
        shutting_down: bool,
    }
}

summary! {
    TaskSummary(TASKS) from models::TaskResource {
        /// Sonarr's database id for the task.
        id: models::TaskId,
        /// The task's display name.
        name: String,
        /// How often the task runs, in minutes.
        interval: i32,
        /// When the task last ran.
        #[schemars(with = "Option<DateTimeSchema>")]
        last_execution: jiff::Timestamp,
        /// When the task is next scheduled to run.
        #[schemars(with = "Option<DateTimeSchema>")]
        next_execution: jiff::Timestamp,
    }
}

summary! {
    UpdateSummary(UPDATES) from models::UpdateResource {
        /// The update's version.
        version: String,
        /// The update branch this release belongs to.
        branch: String,
        /// When the update was released.
        #[schemars(with = "Option<DateTimeSchema>")]
        release_date: jiff::Timestamp,
        /// Whether this update is currently installed.
        installed: bool,
        /// Whether this is the latest available update.
        latest: bool,
    }
}

summary! {
    BackupSummary(BACKUPS) from models::BackupResource {
        /// Sonarr's database id for the backup.
        id: models::BackupId,
        /// The backup file's name.
        name: String,
        /// The backup file's path.
        path: String,
        /// The backup file's size, in bytes.
        size: i64,
        /// When the backup was created.
        #[schemars(with = "Option<DateTimeSchema>")]
        time: jiff::Timestamp,
    }
}

summary! {
    BackupRestoreSummary(BACKUP_RESTORE) from models::BackupRestoreResource {
        /// Whether Sonarr must be restarted to load the restored backup. A
        /// restore never restarts Sonarr itself.
        restart_required: bool,
    }
}

summary! {
    LogSummary(LOG_PAGE) from models::LogResource {
        /// When the entry was logged.
        #[schemars(with = "Option<DateTimeSchema>")]
        time: jiff::Timestamp,
        /// The entry's severity level.
        level: String,
        /// The logger that produced the entry.
        logger: String,
        /// The log message.
        message: String,
    }
}

summary! {
    LogFileSummary(LOG_FILES) from models::LogFileResource {
        /// The log file's name.
        filename: String,
        /// When the log file was last written to.
        #[schemars(with = "Option<DateTimeSchema>")]
        last_write_time: jiff::Timestamp,
    }
}

summary! {
    NamingSummary(NAMING) from models::NamingConfigResource {
        /// Whether Sonarr renames episode files to match the naming format.
        rename_episodes: bool,
        /// Whether characters illegal in file names are replaced instead of
        /// removed.
        replace_illegal_characters: bool,
        /// The naming format applied to standard episodes.
        standard_episode_format: String,
        /// The naming format applied to daily episodes.
        daily_episode_format: String,
        /// The naming format applied to anime episodes.
        anime_episode_format: String,
        /// The naming format applied to series folders.
        series_folder_format: String,
        /// The naming format applied to season folders.
        season_folder_format: String,
        /// The naming format applied to specials folders.
        specials_folder_format: String,
    }
}

summary! {
    NamingExamplesSummary(NAMING_EXAMPLES) from models::NamingExampleResource {
        /// An example file name for a single standard episode.
        single_episode_example: String,
        /// An example file name for a multi-episode standard file.
        multi_episode_example: String,
        /// An example file name for a daily episode.
        daily_episode_example: String,
        /// An example file name for a single anime episode.
        anime_episode_example: String,
        /// An example file name for a multi-episode anime file.
        anime_multi_episode_example: String,
        /// An example series folder name.
        series_folder_example: String,
        /// An example season folder name.
        season_folder_example: String,
        /// An example specials folder name.
        specials_folder_example: String,
    }
}

summary! {
    MediaManagementSummary(MEDIA_MANAGEMENT) from models::MediaManagementConfigResource {
        /// The folder deleted files are moved to instead of being removed outright.
        recycle_bin: String,
        /// How many days files are kept in the recycle bin before being purged.
        recycle_bin_cleanup_days: i32,
        /// Whether propers and repacks are preferred, downloaded, or ignored.
        download_propers_and_repacks: models::ProperDownloadTypes,
        /// Whether an empty folder is created for a series as soon as it is
        /// added.
        create_empty_series_folders: bool,
        /// Whether empty series and season folders are deleted during disk
        /// scans.
        delete_empty_folders: bool,
        /// Whether hardlinks are used instead of copying files during import,
        /// when possible.
        copy_using_hardlinks: bool,
        /// Whether extra files alongside the media file are imported too.
        import_extra_files: bool,
        /// When an episode's title must be known before it can be imported.
        episode_title_required: models::EpisodeTitleRequiredType,
    }
}

summary! {
    IndexerSettingsSummary(INDEXER_SETTINGS) from models::IndexerConfigResource {
        /// The minimum age, in minutes, a Usenet release must be before it is
        /// grabbed.
        minimum_age: i32,
        /// How long releases are retained, in days.
        retention: i32,
        /// The maximum release size, in megabytes.
        maximum_size: i32,
        /// How often RSS feeds are synced, in minutes.
        rss_sync_interval: i32,
    }
}

summary! {
    DownloadClientSettingsSummary(DOWNLOAD_CLIENT_SETTINGS) from models::DownloadClientConfigResource {
        /// Watch download clients for completed downloads and import them.
        enable_completed_download_handling: bool,
        /// Automatically search for a replacement when a download fails.
        auto_redownload_failed: bool,
        /// Automatically search for a replacement when a download triggered by
        /// an interactive search fails.
        auto_redownload_failed_from_interactive_search: bool,
    }
}

summary! {
    ImportListSettingsSummary(IMPORT_LIST_SETTINGS) from models::ImportListConfigResource {
        /// What Sonarr does with series that are removed from an import list.
        list_sync_level: models::ListSyncLevelType,
        /// The tag applied to series added or kept by list sync.
        list_sync_tag: i32,
    }
}

#[cfg(test)]
mod tests {
    use schemars::JsonSchema;

    use super::*;

    /// The keys a summary's schema declares, and the keys `view` reads.
    fn keys<S: JsonSchema>(view: crate::View) -> (Vec<String>, Vec<&'static str>) {
        let schema = schemars::schema_for!(S);
        let declared = schema
            .get("properties")
            .and_then(serde_json::Value::as_object)
            .map_or_default(|properties| properties.keys().cloned().collect());
        let shown = view.columns().iter().map(crate::Column::key).collect();
        (declared, shown)
    }

    macro_rules! summaries {
        ($($(#[$meta:meta])* $name:ident($view:ident)),+ $(,)?) => {
            vec![$($(#[$meta])* (stringify!($name), keys::<$name>(crate::views::$view)),)+]
        };
    }

    #[test]
    fn every_summary_keeps_only_and_nearly_all_of_its_view_columns() {
        let all = summaries![
            SeriesSummary(SERIES),
            SeasonSummary(SEASON),
            RenamePreviewSummary(RENAME_PREVIEW),
            EpisodeSummary(EPISODES),
            EpisodeFileSummary(EPISODE_FILES),
            QueueSummary(QUEUE_ITEM),
            QueueStatusSummary(QUEUE_STATUS),
            HistorySummary(HISTORY),
            BlocklistSummary(BLOCKLIST_PAGE),
            ReleaseSummary(RELEASES),
            #[cfg(feature = "v5")]
            ReleaseDecisionSummary(RELEASE_DECISIONS),
            ParseSummary(PARSE),
            ManualImportSummary(MANUAL_IMPORT),
            CommandSummary(COMMANDS),
            #[cfg(feature = "v5")]
            StatisticsSummary(STATISTICS),
            QualityProfileSummary(QUALITY_PROFILES),
            LanguageProfileSummary(LANGUAGE_PROFILES),
            LanguageSummary(LANGUAGES),
            IndexerFlagSummary(INDEXER_FLAGS),
            QualityDefinitionSummary(QUALITY_DEFINITIONS),
            QualityDefinitionLimitsSummary(QUALITY_DEFINITION_LIMITS),
            DelayProfileSummary(DELAY_PROFILES),
            ReleaseProfileSummary(RELEASE_PROFILES),
            RootFolderSummary(ROOT_FOLDERS),
            TagSummary(TAGS),
            TagDetailsSummary(TAG_DETAILS),
            CustomFormatSummary(CUSTOM_FORMATS),
            AutoTaggingSpecificationSummary(SPECIFICATION_SCHEMA),
            AutoTaggingSummary(AUTO_TAGGING),
            ExclusionSummary(EXCLUSIONS),
            RemotePathMappingSummary(REMOTE_PATH_MAPPINGS),
            SystemStatusSummary(SYSTEM_STATUS),
            ApiInfoSummary(API_INFO),
            HealthSummary(HEALTH),
            DiskSpaceSummary(DISK_SPACE),
            RestartSummary(RESTART),
            ShutdownSummary(SHUTDOWN),
            TaskSummary(TASKS),
            UpdateSummary(UPDATES),
            BackupSummary(BACKUPS),
            BackupRestoreSummary(BACKUP_RESTORE),
            LogSummary(LOG_PAGE),
            LogFileSummary(LOG_FILES),
            NamingSummary(NAMING),
            NamingExamplesSummary(NAMING_EXAMPLES),
            MediaManagementSummary(MEDIA_MANAGEMENT),
            IndexerSettingsSummary(INDEXER_SETTINGS),
            DownloadClientSettingsSummary(DOWNLOAD_CLIENT_SETTINGS),
            ImportListSettingsSummary(IMPORT_LIST_SETTINGS),
            ProviderSummary(PROVIDERS),
            ProviderSchemaSummary(PROVIDER_SCHEMA),
            ProviderTestSummary(PROVIDER_TEST),
            ProviderTestAllSummary(PROVIDER_TEST_ALL),
        ];
        for (name, (declared, shown)) in all {
            assert!(!declared.is_empty(), "{name}");
            for key in &declared {
                assert!(shown.contains(&key.as_str()), "{name} declares {key}");
            }
            let missing: Vec<_> = shown
                .iter()
                .filter(|key| !declared.contains(&(**key).to_owned()))
                .collect();
            let expected: &[&str] = if name == "ManualImportSummary" {
                &["seriesId"]
            } else {
                &[]
            };
            assert_eq!(missing, expected.iter().collect::<Vec<_>>(), "{name}");
        }
    }
}
