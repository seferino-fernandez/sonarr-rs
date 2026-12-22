//! The catalogue's views over redacted JSON, one per resource shape.

use crate::view::{Column, View};

const fn col(key: &'static str, label: &'static str) -> Column {
    Column::new(key, label)
}

const SERIES_COLUMNS: &[Column] = &[
    col("id", "ID"),
    col("title", "Title"),
    col("year", "Year"),
    col("status", "Status"),
    col("monitored", "Monitored"),
    col("tvdbId", "TVDB"),
    col("path", "Path"),
];

const EPISODE_COLUMNS: &[Column] = &[
    col("id", "ID"),
    col("seriesId", "Series ID"),
    col("seasonNumber", "Season"),
    col("episodeNumber", "Episode"),
    col("title", "Title"),
    col("airDateUtc", "Aired"),
    col("hasFile", "Has File"),
    col("monitored", "Monitored"),
];

const HISTORY_COLUMNS: &[Column] = &[
    col("id", "ID"),
    col("eventType", "Event"),
    col("seriesId", "Series ID"),
    col("episodeId", "Episode ID"),
    col("sourceTitle", "Source Title"),
    col("date", "Date"),
];

const COMMAND_COLUMNS: &[Column] = &[
    col("id", "ID"),
    col("name", "Name"),
    col("status", "Status"),
    col("queued", "Queued"),
    col("ended", "Ended"),
];

/// Library series and lookup results.
pub const SERIES: View = View::Columns {
    columns: SERIES_COLUMNS,
};

/// Part of the series library.
pub const SERIES_PAGE: View = View::Nested {
    key: "records",
    columns: SERIES_COLUMNS,
};

/// One season of a series.
pub const SEASON: View = View::Fields {
    fields: &[col("seasonNumber", "Season"), col("monitored", "Monitored")],
};

/// The renames Sonarr would apply.
pub const RENAME_PREVIEW: View = View::Columns {
    columns: &[
        col("episodeFileId", "Episode File ID"),
        col("seasonNumber", "Season"),
        Column::list("episodeNumbers", "Episodes", ", "),
        col("existingPath", "Existing Path"),
        col("newPath", "New Path"),
    ],
};

/// Episodes, including the calendar.
pub const EPISODES: View = View::Columns {
    columns: EPISODE_COLUMNS,
};

/// A page of episodes, such as the wanted lists.
pub const EPISODE_PAGE: View = View::Nested {
    key: "records",
    columns: EPISODE_COLUMNS,
};

/// Episode files.
pub const EPISODE_FILES: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("seasonNumber", "Season"),
        col("relativePath", "Relative Path"),
        col("size", "Size"),
        col("releaseGroup", "Release Group"),
    ],
};

const QUEUE_COLUMNS: &[Column] = &[
    col("id", "ID"),
    col("title", "Title"),
    col("status", "Status"),
    col("seriesId", "Series ID"),
    col("size", "Size"),
    col("sizeleft", "Sizeleft"),
    col("timeleft", "Timeleft"),
    col("indexer", "Indexer"),
];

/// A page of the download queue.
pub const QUEUE_PAGE: View = View::Nested {
    key: "records",
    columns: QUEUE_COLUMNS,
};

/// One queue item.
pub const QUEUE_ITEM: View = View::Columns {
    columns: QUEUE_COLUMNS,
};

/// Aggregate queue counts.
pub const QUEUE_STATUS: View = View::Fields {
    fields: &[
        col("totalCount", "Total"),
        col("count", "Count"),
        col("unknownCount", "Unknown"),
        col("errors", "Errors"),
        col("warnings", "Warnings"),
    ],
};

/// A page of history records.
pub const HISTORY_PAGE: View = View::Nested {
    key: "records",
    columns: HISTORY_COLUMNS,
};

/// History records.
pub const HISTORY: View = View::Columns {
    columns: HISTORY_COLUMNS,
};

/// A page of blocklist entries.
pub const BLOCKLIST_PAGE: View = View::Nested {
    key: "records",
    columns: &[
        col("id", "ID"),
        col("seriesId", "Series ID"),
        col("sourceTitle", "Source Title"),
        col("date", "Date"),
        col("protocol", "Protocol"),
        col("indexer", "Indexer"),
    ],
};

/// Releases found by an indexer search.
pub const RELEASES: View = View::Columns {
    columns: &[
        col("title", "Title"),
        col("indexerId", "Indexer ID"),
        col("protocol", "Protocol"),
        col("size", "Size"),
        col("ageHours", "Age (h)"),
        col("seeders", "Seeders"),
        col("approved", "Approved"),
        col("guid", "GUID"),
    ],
};

/// Releases with Sonarr's decision on each.
#[cfg(feature = "v5")]
pub const RELEASE_DECISIONS: View = View::Columns {
    columns: &[
        col("release", "Release"),
        col("decision", "Decision"),
        col("customFormatScore", "Custom Format Score"),
    ],
};

/// A parsed release title.
pub const PARSE: View = View::Fields {
    fields: &[
        col("title", "Title"),
        col("parsedEpisodeInfo", "Parsed"),
        col("series", "Series"),
        Column::list("languages", "Languages", ", "),
        col("customFormatScore", "Custom Format Score"),
    ],
};

/// Manual-import candidates.
pub const MANUAL_IMPORT: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("path", "Path"),
        col("seriesId", "Series ID"),
        Column::list("episodes", "Episodes", ", "),
        col("quality", "Quality"),
        Column::list("languages", "Languages", ", "),
        col("releaseGroup", "Release Group"),
        Column::list("rejections", "Rejections", "; "),
    ],
};

/// Commands.
pub const COMMANDS: View = View::Columns {
    columns: COMMAND_COLUMNS,
};

/// Library-wide counts.
#[cfg(feature = "v5")]
pub const STATISTICS: View = View::Fields {
    fields: &[
        col("seriesCount", "Series"),
        col("monitoredSeriesCount", "Monitored Series"),
        col("completedSeriesCount", "Completed Series"),
        col("continuingSeriesCount", "Continuing Series"),
        col("endedSeriesCount", "Ended Series"),
        col("upcomingSeriesCount", "Upcoming Series"),
        col("deletedSeriesCount", "Deleted Series"),
        col("standardSeriesCount", "Standard Series"),
        col("dailySeriesCount", "Daily Series"),
        col("animeSeriesCount", "Anime Series"),
        col("seasonCount", "Seasons"),
        col("completedSeasonCount", "Completed Seasons"),
        col("totalEpisodeCount", "Episodes"),
        col("monitoredEpisodeCount", "Monitored Episodes"),
        col("downloadedEpisodeCount", "Downloaded Episodes"),
        col("missingEpisodeCount", "Missing Episodes"),
        col("unairedEpisodeCount", "Unaired Episodes"),
        col("episodeFileCount", "Episode Files"),
        col("sizeOnDisk", "Size On Disk"),
    ],
};

/// Quality profiles.
pub const QUALITY_PROFILES: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("upgradeAllowed", "Upgrade Allowed"),
        col("cutoff", "Cutoff"),
    ],
};

/// Language profiles.
pub const LANGUAGE_PROFILES: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("upgradeAllowed", "Upgrade Allowed"),
    ],
};

const NAMED_COLUMNS: &[Column] = &[col("id", "ID"), col("name", "Name")];

/// The languages Sonarr recognizes.
pub const LANGUAGES: View = View::Columns {
    columns: NAMED_COLUMNS,
};

/// Indexer flags.
pub const INDEXER_FLAGS: View = View::Columns {
    columns: NAMED_COLUMNS,
};

/// Quality definitions.
pub const QUALITY_DEFINITIONS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("title", "Title"),
        col("weight", "Weight"),
        col("minSize", "Min Size"),
        col("maxSize", "Max Size"),
        col("preferredSize", "Preferred Size"),
    ],
};

/// The size bounds a quality definition may use.
pub const QUALITY_DEFINITION_LIMITS: View = View::Fields {
    fields: &[col("min", "Min"), col("max", "Max")],
};

/// Delay profiles.
pub const DELAY_PROFILES: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("order", "Order"),
        col("preferredProtocol", "Protocol"),
        col("enableUsenet", "Usenet"),
        col("enableTorrent", "Torrent"),
        col("usenetDelay", "Usenet Delay"),
        col("torrentDelay", "Torrent Delay"),
        Column::list("tags", "Tags", ", "),
    ],
};

/// Release profiles.
pub const RELEASE_PROFILES: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("enabled", "Enabled"),
        col("indexerId", "Indexer ID"),
        Column::list("tags", "Tags", ", "),
    ],
};

/// Root folders.
pub const ROOT_FOLDERS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("path", "Path"),
        col("accessible", "Accessible"),
        col("freeSpace", "Free Space"),
        col("totalSpace", "Total Space"),
    ],
};

/// Tags.
pub const TAGS: View = View::Columns {
    columns: &[col("id", "ID"), col("label", "Label")],
};

/// Tags with the resources that reference them.
pub const TAG_DETAILS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("label", "Label"),
        Column::list("seriesIds", "Series", ", "),
        Column::list("delayProfileIds", "Delay Profiles", ", "),
        Column::list("importListIds", "Import Lists", ", "),
        Column::list("notificationIds", "Notifications", ", "),
        Column::list("restrictionIds", "Release Profiles", ", "),
        Column::list("indexerIds", "Indexers", ", "),
        Column::list("downloadClientIds", "Download Clients", ", "),
        Column::list("autoTagIds", "Auto Tags", ", "),
    ],
};

/// Custom formats.
pub const CUSTOM_FORMATS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("includeCustomFormatWhenRenaming", "Include When Renaming"),
    ],
};

/// The specification implementations a custom format or auto-tagging rule
/// can use.
pub const SPECIFICATION_SCHEMA: View = View::Columns {
    columns: &[
        col("implementation", "Implementation"),
        col("implementationName", "Name"),
    ],
};

/// Auto-tagging rules.
pub const AUTO_TAGGING: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("removeTagsAutomatically", "Remove Tags Automatically"),
        Column::list("tags", "Tags", ", "),
    ],
};

const EXCLUSION_COLUMNS: &[Column] = &[
    col("id", "ID"),
    col("tvdbId", "TVDB ID"),
    col("title", "Title"),
];

/// Import-list exclusions.
pub const EXCLUSIONS: View = View::Columns {
    columns: EXCLUSION_COLUMNS,
};

/// A page of import-list exclusions.
pub const EXCLUSION_PAGE: View = View::Nested {
    key: "records",
    columns: EXCLUSION_COLUMNS,
};

/// Remote path mappings.
pub const REMOTE_PATH_MAPPINGS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("host", "Host"),
        col("remotePath", "Remote Path"),
        col("localPath", "Local Path"),
    ],
};

/// Sonarr's version and runtime.
pub const SYSTEM_STATUS: View = View::Fields {
    fields: &[
        col("appName", "App"),
        col("version", "Version"),
        col("branch", "Branch"),
        col("osName", "OS"),
        col("osVersion", "OS Version"),
        col("runtimeName", "Runtime"),
        col("runtimeVersion", "Runtime Version"),
        col("databaseType", "Database"),
        col("isDocker", "Docker"),
        col("startTime", "Started"),
    ],
};

/// The current and deprecated API versions.
pub const API_INFO: View = View::Fields {
    fields: &[
        col("current", "Current"),
        Column::list("deprecated", "Deprecated", ", "),
    ],
};

/// Active health-check warnings.
pub const HEALTH: View = View::Columns {
    columns: &[
        col("source", "Source"),
        col("message", "Message"),
        col("wikiUrl", "Wiki"),
    ],
};

/// Free and total space per disk.
pub const DISK_SPACE: View = View::Columns {
    columns: &[
        col("path", "Path"),
        col("label", "Label"),
        col("freeSpace", "Free"),
        col("totalSpace", "Total"),
    ],
};

/// Whether Sonarr is restarting.
pub const RESTART: View = View::Fields {
    fields: &[col("restarting", "Restarting")],
};

/// Whether Sonarr is shutting down.
pub const SHUTDOWN: View = View::Fields {
    fields: &[col("shuttingDown", "Shutting Down")],
};

/// Scheduled tasks.
pub const TASKS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("interval", "Interval"),
        col("lastExecution", "Last Execution"),
        col("nextExecution", "Next Execution"),
    ],
};

/// Available application updates.
pub const UPDATES: View = View::Columns {
    columns: &[
        col("version", "Version"),
        col("branch", "Branch"),
        col("releaseDate", "Released"),
        col("installed", "Installed"),
        col("latest", "Latest"),
    ],
};

/// Backups.
pub const BACKUPS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("path", "Path"),
        col("size", "Size"),
        col("time", "Time"),
    ],
};

/// Whether a restore needs a restart.
pub const BACKUP_RESTORE: View = View::Fields {
    fields: &[col("restartRequired", "Restart Required")],
};

/// A page of log entries.
pub const LOG_PAGE: View = View::Nested {
    key: "records",
    columns: &[
        col("time", "Time"),
        col("level", "Level"),
        col("logger", "Logger"),
        col("message", "Message"),
    ],
};

/// Log files.
pub const LOG_FILES: View = View::Columns {
    columns: &[
        col("filename", "Filename"),
        col("lastWriteTime", "Last Written"),
    ],
};

/// The retained text of one log file.
pub const LOG_FILE: View = View::Fields {
    fields: &[
        col("filename", "Filename"),
        col("totalLines", "Total Lines"),
        col("returnedLines", "Returned Lines"),
        col("truncated", "Truncated"),
        col("content", "Content"),
    ],
};

/// The naming config.
pub const NAMING: View = View::Fields {
    fields: &[
        col("renameEpisodes", "Rename Episodes"),
        col("replaceIllegalCharacters", "Replace Illegal Characters"),
        col("standardEpisodeFormat", "Standard Episode Format"),
        col("dailyEpisodeFormat", "Daily Episode Format"),
        col("animeEpisodeFormat", "Anime Episode Format"),
        col("seriesFolderFormat", "Series Folder Format"),
        col("seasonFolderFormat", "Season Folder Format"),
        col("specialsFolderFormat", "Specials Folder Format"),
    ],
};

/// Example file names rendered from a naming config.
pub const NAMING_EXAMPLES: View = View::Fields {
    fields: &[
        col("singleEpisodeExample", "Single Episode"),
        col("multiEpisodeExample", "Multi Episode"),
        col("dailyEpisodeExample", "Daily Episode"),
        col("animeEpisodeExample", "Anime Episode"),
        col("animeMultiEpisodeExample", "Anime Multi Episode"),
        col("seriesFolderExample", "Series Folder"),
        col("seasonFolderExample", "Season Folder"),
        col("specialsFolderExample", "Specials Folder"),
    ],
};

/// The media-management config.
pub const MEDIA_MANAGEMENT: View = View::Fields {
    fields: &[
        col("recycleBin", "Recycle Bin"),
        col("recycleBinCleanupDays", "Recycle Bin Cleanup Days"),
        col("downloadPropersAndRepacks", "Propers and Repacks"),
        col("createEmptySeriesFolders", "Create Empty Series Folders"),
        col("deleteEmptyFolders", "Delete Empty Folders"),
        col("copyUsingHardlinks", "Use Hardlinks"),
        col("importExtraFiles", "Import Extra Files"),
        col("episodeTitleRequired", "Episode Title Required"),
    ],
};

/// The indexer config.
pub const INDEXER_SETTINGS: View = View::Fields {
    fields: &[
        col("minimumAge", "Minimum Age"),
        col("retention", "Retention"),
        col("maximumSize", "Maximum Size"),
        col("rssSyncInterval", "RSS Sync Interval"),
    ],
};

/// The download-client config.
pub const DOWNLOAD_CLIENT_SETTINGS: View = View::Fields {
    fields: &[
        col(
            "enableCompletedDownloadHandling",
            "Completed Download Handling",
        ),
        col("autoRedownloadFailed", "Redownload Failed"),
        col(
            "autoRedownloadFailedFromInteractiveSearch",
            "Redownload Failed From Interactive Search",
        ),
    ],
};

/// The import-list config.
pub const IMPORT_LIST_SETTINGS: View = View::Fields {
    fields: &[
        col("listSyncLevel", "List Sync Level"),
        col("listSyncTag", "List Sync Tag"),
    ],
};

/// Any one settings section; each section's own view names its fields.
pub const SETTINGS: View = View::Fields { fields: &[] };

/// Configured providers of one kind.
pub const PROVIDERS: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("implementation", "Implementation"),
        Column::list("tags", "Tags", ", "),
    ],
};

/// The implementation templates of one provider kind.
pub const PROVIDER_SCHEMA: View = View::Columns {
    columns: &[
        col("implementation", "Implementation"),
        col("implementationName", "Name"),
        col("configContract", "Config Contract"),
    ],
};

/// The result of testing one provider.
pub const PROVIDER_TEST: View = View::Fields {
    fields: &[
        col("isValid", "Valid"),
        col("validationFailures", "Validation Failures"),
    ],
};

/// The results of testing every provider of one kind.
pub const PROVIDER_TEST_ALL: View = View::Columns {
    columns: &[
        col("id", "ID"),
        col("name", "Name"),
        col("isValid", "Valid"),
        col("validationFailures", "Validation Failures"),
    ],
};

/// A write's receipt.
pub const RECEIPT: View = View::Receipt;
