//! Building an upstream string enum from a string gives the same variant as
//! deserializing it: `FromStr` (and, for open enums, `From<String>`) map every
//! known wire value to its named variant, so a known value never ends up in
//! `Other`, and `as_str` returns the wire value back.

use sonarr_core::models::*;

/// A wire value no Sonarr release sends today.
const UNKNOWN: &str = "someFutureValue";

/// One test per enum: every known wire value parses (through `FromStr` and
/// `From<String>`) to its variant and `as_str`s back, and [`UNKNOWN`] lands
/// in `Other` verbatim.
macro_rules! canonical {
    ($($test:ident: $enum:ident { $($wire:literal => $variant:ident,)+ })+) => {
        $(
            #[test]
            fn $test() {
                for (wire, expected) in [$(($wire, $enum::$variant)),+] {
                    // `FromStr` is infallible, so the pattern is irrefutable.
                    let Ok(parsed) = wire.parse::<$enum>();
                    assert_eq!(parsed, expected, "FromStr of {wire:?}");
                    assert_eq!($enum::from(wire.to_string()), expected, "From of {wire:?}");
                    assert_eq!(expected.as_str(), wire);
                }

                let unknown = $enum::Other(UNKNOWN.to_string());
                let Ok(parsed) = UNKNOWN.parse::<$enum>();
                assert_eq!(parsed, unknown);
                assert_eq!($enum::from(UNKNOWN.to_string()), unknown);
                assert_eq!(unknown.as_str(), UNKNOWN);
            }
        )+
    };
}

/// One test per closed enum: every known wire value parses through `FromStr`
/// to its variant and `as_str`s back, and [`UNKNOWN`] is refused as invalid
/// input.
macro_rules! canonical_closed {
    ($($test:ident: $enum:ident { $($wire:literal => $variant:ident,)+ })+) => {
        $(
            #[test]
            fn $test() {
                for (wire, expected) in [$(($wire, $enum::$variant)),+] {
                    assert_eq!(wire.parse::<$enum>().ok(), Some(expected.clone()), "FromStr of {wire:?}");
                    assert_eq!(expected.as_str(), wire);
                }

                assert!(matches!(
                    UNKNOWN.parse::<$enum>(),
                    Err(sonarr_core::Error::InvalidInput { .. })
                ));
            }
        )+
    };
}

canonical_closed! {
    apply_tags: ApplyTags {
        "add" => Add,
        "remove" => Remove,
        "replace" => Replace,
    }
    import_mode: ImportMode {
        "auto" => Auto,
        "move" => Move,
        "copy" => Copy,
    }
    sort_direction: SortDirection {
        "default" => Default,
        "ascending" => Ascending,
        "descending" => Descending,
    }
}

#[test]
fn sort_direction_aliases_canonicalize() {
    for (alias, expected, wire) in [
        ("asc", SortDirection::Ascending, "ascending"),
        ("desc", SortDirection::Descending, "descending"),
    ] {
        let parsed = alias.parse::<SortDirection>().ok();
        assert_eq!(parsed, Some(expected));
        assert_eq!(parsed.as_ref().map(SortDirection::as_str), Some(wire));
    }
}

#[test]
fn matching_is_case_sensitive() {
    assert_eq!(
        SeriesStatusType::from("Continuing".to_string()),
        SeriesStatusType::Other("Continuing".to_string())
    );
}

canonical! {
    authentication_required_type: AuthenticationRequiredType {
        "enabled" => Enabled,
        "disabledForLocalAddresses" => DisabledForLocalAddresses,
        "disabledForLocalhost" => DisabledForLocalhost,
    }
    authentication_type: AuthenticationType {
        "none" => None,
        "basic" => Basic,
        "forms" => Forms,
        "external" => External,
        "oidc" => Oidc,
    }
    backup_type: BackupType {
        "scheduled" => Scheduled,
        "manual" => Manual,
        "update" => Update,
    }
    certificate_validation_type: CertificateValidationType {
        "enabled" => Enabled,
        "disabledForLocalAddresses" => DisabledForLocalAddresses,
        "disabled" => Disabled,
    }
    command_priority: CommandPriority {
        "normal" => Normal,
        "high" => High,
        "low" => Low,
    }
    command_result: CommandResult {
        "unknown" => Unknown,
        "successful" => Successful,
        "unsuccessful" => Unsuccessful,
        "indeterminate" => Indeterminate,
    }
    command_status: CommandStatus {
        "queued" => Queued,
        "started" => Started,
        "completed" => Completed,
        "failed" => Failed,
        "aborted" => Aborted,
        "cancelled" => Cancelled,
        "orphaned" => Orphaned,
    }
    command_trigger: CommandTrigger {
        "unspecified" => Unspecified,
        "manual" => Manual,
        "scheduled" => Scheduled,
    }
    database_type: DatabaseType {
        "sqLite" => SqLite,
        "postgreSQL" => PostgreSql,
    }
    download_protocol: DownloadProtocol {
        "unknown" => Unknown,
        "usenet" => Usenet,
        "torrent" => Torrent,
    }
    episode_history_event_type: EpisodeHistoryEventType {
        "unknown" => Unknown,
        "grabbed" => Grabbed,
        "seriesFolderImported" => SeriesFolderImported,
        "downloadFolderImported" => DownloadFolderImported,
        "downloadFailed" => DownloadFailed,
        "episodeFileDeleted" => EpisodeFileDeleted,
        "episodeFileRenamed" => EpisodeFileRenamed,
        "downloadIgnored" => DownloadIgnored,
    }
    episode_title_required_type: EpisodeTitleRequiredType {
        "always" => Always,
        "bulkSeasonReleases" => BulkSeasonReleases,
        "never" => Never,
    }
    file_date_type: FileDateType {
        "none" => None,
        "localAirDate" => LocalAirDate,
        "utcAirDate" => UtcAirDate,
    }
    health_check_result: HealthCheckResult {
        "ok" => Ok,
        "notice" => Notice,
        "warning" => Warning,
        "error" => Error,
    }
    import_list_type: ImportListType {
        "program" => Program,
        "plex" => Plex,
        "trakt" => Trakt,
        "simkl" => Simkl,
        "other" => OtherSource,
        "advanced" => Advanced,
    }
    list_sync_level_type: ListSyncLevelType {
        "disabled" => Disabled,
        "logOnly" => LogOnly,
        "keepAndUnmonitor" => KeepAndUnmonitor,
        "keepAndTag" => KeepAndTag,
    }
    media_cover_types: MediaCoverTypes {
        "unknown" => Unknown,
        "poster" => Poster,
        "banner" => Banner,
        "fanart" => Fanart,
        "screenshot" => Screenshot,
        "headshot" => Headshot,
        "clearlogo" => Clearlogo,
    }
    monitor_types: MonitorTypes {
        "unknown" => Unknown,
        "all" => All,
        "future" => Future,
        "missing" => Missing,
        "existing" => Existing,
        "firstSeason" => FirstSeason,
        "lastSeason" => LastSeason,
        "latestSeason" => LatestSeason,
        "pilot" => Pilot,
        "recent" => Recent,
        "monitorSpecials" => MonitorSpecials,
        "unmonitorSpecials" => UnmonitorSpecials,
        "none" => None,
        "skip" => Skip,
    }
    new_item_monitor_types: NewItemMonitorTypes {
        "all" => All,
        "none" => None,
    }
    privacy_level: PrivacyLevel {
        "normal" => Normal,
        "password" => Password,
        "apiKey" => ApiKey,
        "userName" => UserName,
    }
    proper_download_types: ProperDownloadTypes {
        "preferAndUpgrade" => PreferAndUpgrade,
        "doNotUpgrade" => DoNotUpgrade,
        "doNotPrefer" => DoNotPrefer,
    }
    provider_message_type: ProviderMessageType {
        "info" => Info,
        "warning" => Warning,
        "error" => Error,
    }
    proxy_type: ProxyType {
        "http" => Http,
        "socks4" => Socks4,
        "socks5" => Socks5,
    }
    quality_source: QualitySource {
        "unknown" => Unknown,
        "television" => Television,
        "televisionRaw" => TelevisionRaw,
        "web" => Web,
        "webRip" => WebRip,
        "dvd" => Dvd,
        "bluray" => Bluray,
        "blurayRaw" => BlurayRaw,
    }
    queue_status: QueueStatus {
        "unknown" => Unknown,
        "queued" => Queued,
        "paused" => Paused,
        "downloading" => Downloading,
        "completed" => Completed,
        "failed" => Failed,
        "warning" => Warning,
        "delay" => Delay,
        "downloadClientUnavailable" => DownloadClientUnavailable,
        "fallback" => Fallback,
    }
    rejection_type: RejectionType {
        "permanent" => Permanent,
        "temporary" => Temporary,
    }
    release_type: ReleaseType {
        "unknown" => Unknown,
        "singleEpisode" => SingleEpisode,
        "multiEpisode" => MultiEpisode,
        "seasonPack" => SeasonPack,
    }
    rescan_after_refresh_type: RescanAfterRefreshType {
        "always" => Always,
        "afterManual" => AfterManual,
        "never" => Never,
    }
    runtime_mode: RuntimeMode {
        "console" => Console,
        "service" => Service,
        "tray" => Tray,
    }
    season_pack_upgrade_type: SeasonPackUpgradeType {
        "all" => All,
        "threshold" => Threshold,
        "any" => Any,
    }
    series_status_type: SeriesStatusType {
        "continuing" => Continuing,
        "ended" => Ended,
        "upcoming" => Upcoming,
        "deleted" => Deleted,
    }
    series_types: SeriesTypes {
        "standard" => Standard,
        "daily" => Daily,
        "anime" => Anime,
    }
    tag_existing_type: TagExistingType {
        "none" => None,
        "add" => Add,
        "sync" => Sync,
    }
    tracked_download_state: TrackedDownloadState {
        "downloading" => Downloading,
        "importBlocked" => ImportBlocked,
        "importPending" => ImportPending,
        "importing" => Importing,
        "imported" => Imported,
        "failedPending" => FailedPending,
        "failed" => Failed,
        "ignored" => Ignored,
    }
    tracked_download_status: TrackedDownloadStatus {
        "ok" => Ok,
        "warning" => Warning,
        "error" => Error,
    }
    update_mechanism: UpdateMechanism {
        "builtIn" => BuiltIn,
        "script" => Script,
        "external" => External,
        "apt" => Apt,
        "docker" => Docker,
    }
}
