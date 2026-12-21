//! Every upstream string enum in `sonarr_core::models` keeps the wire values it
//! knows as named variants. Enums Sonarr sends preserve any value they do not
//! know in `Other`, so a newer Sonarr never fails a whole response; enums only
//! the client sends reject it.

use std::fmt::{Debug, Display};

use serde::Serialize;
use serde::de::DeserializeOwned;
use sonarr_core::models::{
    ApplyTags, AuthenticationRequiredType, AuthenticationType, BackupType,
    CertificateValidationType, CommandPriority, CommandResult, CommandStatus, CommandTrigger,
    DatabaseType, DownloadProtocol, EpisodeHistoryEventType, EpisodeTitleRequiredType,
    FileDateType, HealthCheckResult, ImportListType, ListSyncLevelType, MediaCoverTypes,
    MonitorTypes, NewItemMonitorTypes, PrivacyLevel, ProperDownloadTypes, ProviderMessageType,
    ProxyType, QualitySource, QueueStatus, RejectionType, ReleaseType, RescanAfterRefreshType,
    RuntimeMode, SeasonPackUpgradeType, SeriesStatusType, SeriesTypes, SortDirection,
    TagExistingType, TrackedDownloadState, TrackedDownloadStatus, UpdateMechanism,
};

/// A wire value no Sonarr release sends today.
const UNKNOWN: &str = "someFutureValue";

/// Asserts each `(wire, expected)` pair deserializes to `expected` (never the
/// fallback), serializes back to the same JSON string and `Display`s as
/// `wire`; then asserts [`UNKNOWN`] lands in `unrecognized` and round-trips
/// verbatim.
#[expect(
    clippy::unwrap_used,
    reason = "a failed round trip is the assertion failing"
)]
fn assert_round_trips<T>(known: &[(&str, T)], unrecognized: &T)
where
    T: Serialize + DeserializeOwned + Display + Debug + PartialEq,
{
    assert_known_round_trip(known);

    let json = serde_json::Value::String(UNKNOWN.to_string());
    let parsed: T = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(&parsed, unrecognized);
    assert_eq!(serde_json::to_value(&parsed).unwrap(), json);
    assert_eq!(parsed.to_string(), UNKNOWN);
}

/// Asserts each `(wire, expected)` pair round-trips as in
/// [`assert_round_trips`], and that [`UNKNOWN`] fails to deserialize.
#[expect(
    clippy::unwrap_used,
    reason = "an unknown value decoding is the assertion failing"
)]
fn assert_closed_round_trips<T>(known: &[(&str, T)])
where
    T: Serialize + DeserializeOwned + Display + Debug + PartialEq,
{
    assert_known_round_trip(known);
    serde_json::from_value::<T>(serde_json::Value::String(UNKNOWN.to_string())).unwrap_err();
}

#[expect(
    clippy::unwrap_used,
    reason = "a failed round trip is the assertion failing"
)]
fn assert_known_round_trip<T>(known: &[(&str, T)])
where
    T: Serialize + DeserializeOwned + Display + Debug + PartialEq,
{
    for (wire, expected) in known {
        let json = serde_json::Value::String((*wire).to_string());
        let parsed: T = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(&parsed, expected, "wire value {wire:?}");
        assert!(
            !format!("{parsed:?}").starts_with("Other("),
            "known wire value {wire:?} fell back to {parsed:?}"
        );
        assert_eq!(serde_json::to_value(&parsed).unwrap(), json);
        assert_eq!(parsed.to_string(), *wire);
    }
}

#[test]
fn open_enum_keeps_a_new_value_and_request_enum_rejects_it() {
    let open: SeriesTypes = serde_json::from_str("\"newValue\"").unwrap();
    assert_eq!(open, SeriesTypes::Other("newValue".to_string()));
    assert_eq!(serde_json::to_string(&open).unwrap(), "\"newValue\"");

    serde_json::from_str::<SortDirection>("\"newValue\"").unwrap_err();
    assert!(matches!(
        "newValue".parse::<SortDirection>(),
        Err(sonarr_core::Error::InvalidInput { .. })
    ));
}

#[test]
fn oidc_parses_as_a_known_authentication_type() {
    let parsed: AuthenticationType = serde_json::from_str("\"oidc\"").unwrap();
    assert_eq!(parsed, AuthenticationType::Oidc);
    assert_eq!(serde_json::to_string(&parsed).unwrap(), "\"oidc\"");
    assert_eq!(parsed.to_string(), "oidc");
}

#[test]
fn disabled_for_localhost_parses_as_a_known_authentication_required_type() {
    let parsed: AuthenticationRequiredType =
        serde_json::from_str("\"disabledForLocalhost\"").unwrap();
    assert_eq!(parsed, AuthenticationRequiredType::DisabledForLocalhost);
    assert_eq!(
        serde_json::to_string(&parsed).unwrap(),
        "\"disabledForLocalhost\""
    );
    assert_eq!(parsed.to_string(), "disabledForLocalhost");
}

#[test]
fn indeterminate_parses_as_a_known_command_result() {
    let parsed: CommandResult = serde_json::from_str("\"indeterminate\"").unwrap();
    assert_eq!(parsed, CommandResult::Indeterminate);
    assert_eq!(serde_json::to_string(&parsed).unwrap(), "\"indeterminate\"");
    assert_eq!(parsed.to_string(), "indeterminate");
}

#[test]
fn apply_tags_keeps_known_values_and_rejects_unknown_ones() {
    assert_closed_round_trips(&[
        ("add", ApplyTags::Add),
        ("remove", ApplyTags::Remove),
        ("replace", ApplyTags::Replace),
    ]);
}

#[test]
fn authentication_required_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("enabled", AuthenticationRequiredType::Enabled),
            (
                "disabledForLocalAddresses",
                AuthenticationRequiredType::DisabledForLocalAddresses,
            ),
            (
                "disabledForLocalhost",
                AuthenticationRequiredType::DisabledForLocalhost,
            ),
        ],
        &AuthenticationRequiredType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn authentication_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("none", AuthenticationType::None),
            ("basic", AuthenticationType::Basic),
            ("forms", AuthenticationType::Forms),
            ("external", AuthenticationType::External),
            ("oidc", AuthenticationType::Oidc),
        ],
        &AuthenticationType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn backup_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("scheduled", BackupType::Scheduled),
            ("manual", BackupType::Manual),
            ("update", BackupType::Update),
        ],
        &BackupType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn certificate_validation_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("enabled", CertificateValidationType::Enabled),
            (
                "disabledForLocalAddresses",
                CertificateValidationType::DisabledForLocalAddresses,
            ),
            ("disabled", CertificateValidationType::Disabled),
        ],
        &CertificateValidationType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn command_priority_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("normal", CommandPriority::Normal),
            ("high", CommandPriority::High),
            ("low", CommandPriority::Low),
        ],
        &CommandPriority::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn command_result_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("unknown", CommandResult::Unknown),
            ("successful", CommandResult::Successful),
            ("unsuccessful", CommandResult::Unsuccessful),
            ("indeterminate", CommandResult::Indeterminate),
        ],
        &CommandResult::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn command_status_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("queued", CommandStatus::Queued),
            ("started", CommandStatus::Started),
            ("completed", CommandStatus::Completed),
            ("failed", CommandStatus::Failed),
            ("aborted", CommandStatus::Aborted),
            ("cancelled", CommandStatus::Cancelled),
            ("orphaned", CommandStatus::Orphaned),
        ],
        &CommandStatus::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn command_trigger_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("unspecified", CommandTrigger::Unspecified),
            ("manual", CommandTrigger::Manual),
            ("scheduled", CommandTrigger::Scheduled),
        ],
        &CommandTrigger::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn database_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("sqLite", DatabaseType::SqLite),
            ("postgreSQL", DatabaseType::PostgreSql),
        ],
        &DatabaseType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn download_protocol_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("unknown", DownloadProtocol::Unknown),
            ("usenet", DownloadProtocol::Usenet),
            ("torrent", DownloadProtocol::Torrent),
        ],
        &DownloadProtocol::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn episode_history_event_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("unknown", EpisodeHistoryEventType::Unknown),
            ("grabbed", EpisodeHistoryEventType::Grabbed),
            (
                "seriesFolderImported",
                EpisodeHistoryEventType::SeriesFolderImported,
            ),
            (
                "downloadFolderImported",
                EpisodeHistoryEventType::DownloadFolderImported,
            ),
            ("downloadFailed", EpisodeHistoryEventType::DownloadFailed),
            (
                "episodeFileDeleted",
                EpisodeHistoryEventType::EpisodeFileDeleted,
            ),
            (
                "episodeFileRenamed",
                EpisodeHistoryEventType::EpisodeFileRenamed,
            ),
            ("downloadIgnored", EpisodeHistoryEventType::DownloadIgnored),
        ],
        &EpisodeHistoryEventType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn episode_title_required_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("always", EpisodeTitleRequiredType::Always),
            (
                "bulkSeasonReleases",
                EpisodeTitleRequiredType::BulkSeasonReleases,
            ),
            ("never", EpisodeTitleRequiredType::Never),
        ],
        &EpisodeTitleRequiredType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn file_date_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("none", FileDateType::None),
            ("localAirDate", FileDateType::LocalAirDate),
            ("utcAirDate", FileDateType::UtcAirDate),
        ],
        &FileDateType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn health_check_result_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("ok", HealthCheckResult::Ok),
            ("notice", HealthCheckResult::Notice),
            ("warning", HealthCheckResult::Warning),
            ("error", HealthCheckResult::Error),
        ],
        &HealthCheckResult::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn import_list_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("program", ImportListType::Program),
            ("plex", ImportListType::Plex),
            ("trakt", ImportListType::Trakt),
            ("simkl", ImportListType::Simkl),
            ("other", ImportListType::OtherSource),
            ("advanced", ImportListType::Advanced),
        ],
        &ImportListType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn list_sync_level_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("disabled", ListSyncLevelType::Disabled),
            ("logOnly", ListSyncLevelType::LogOnly),
            ("keepAndUnmonitor", ListSyncLevelType::KeepAndUnmonitor),
            ("keepAndTag", ListSyncLevelType::KeepAndTag),
        ],
        &ListSyncLevelType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn media_cover_types_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("unknown", MediaCoverTypes::Unknown),
            ("poster", MediaCoverTypes::Poster),
            ("banner", MediaCoverTypes::Banner),
            ("fanart", MediaCoverTypes::Fanart),
            ("screenshot", MediaCoverTypes::Screenshot),
            ("headshot", MediaCoverTypes::Headshot),
            ("clearlogo", MediaCoverTypes::Clearlogo),
        ],
        &MediaCoverTypes::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn monitor_types_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("unknown", MonitorTypes::Unknown),
            ("all", MonitorTypes::All),
            ("future", MonitorTypes::Future),
            ("missing", MonitorTypes::Missing),
            ("existing", MonitorTypes::Existing),
            ("firstSeason", MonitorTypes::FirstSeason),
            ("lastSeason", MonitorTypes::LastSeason),
            ("latestSeason", MonitorTypes::LatestSeason),
            ("pilot", MonitorTypes::Pilot),
            ("recent", MonitorTypes::Recent),
            ("monitorSpecials", MonitorTypes::MonitorSpecials),
            ("unmonitorSpecials", MonitorTypes::UnmonitorSpecials),
            ("none", MonitorTypes::None),
            ("skip", MonitorTypes::Skip),
        ],
        &MonitorTypes::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn new_item_monitor_types_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("all", NewItemMonitorTypes::All),
            ("none", NewItemMonitorTypes::None),
        ],
        &NewItemMonitorTypes::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn privacy_level_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("normal", PrivacyLevel::Normal),
            ("password", PrivacyLevel::Password),
            ("apiKey", PrivacyLevel::ApiKey),
            ("userName", PrivacyLevel::UserName),
        ],
        &PrivacyLevel::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn proper_download_types_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("preferAndUpgrade", ProperDownloadTypes::PreferAndUpgrade),
            ("doNotUpgrade", ProperDownloadTypes::DoNotUpgrade),
            ("doNotPrefer", ProperDownloadTypes::DoNotPrefer),
        ],
        &ProperDownloadTypes::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn provider_message_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("info", ProviderMessageType::Info),
            ("warning", ProviderMessageType::Warning),
            ("error", ProviderMessageType::Error),
        ],
        &ProviderMessageType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn proxy_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("http", ProxyType::Http),
            ("socks4", ProxyType::Socks4),
            ("socks5", ProxyType::Socks5),
        ],
        &ProxyType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn quality_source_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("unknown", QualitySource::Unknown),
            ("television", QualitySource::Television),
            ("televisionRaw", QualitySource::TelevisionRaw),
            ("web", QualitySource::Web),
            ("webRip", QualitySource::WebRip),
            ("dvd", QualitySource::Dvd),
            ("bluray", QualitySource::Bluray),
            ("blurayRaw", QualitySource::BlurayRaw),
        ],
        &QualitySource::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn queue_status_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("unknown", QueueStatus::Unknown),
            ("queued", QueueStatus::Queued),
            ("paused", QueueStatus::Paused),
            ("downloading", QueueStatus::Downloading),
            ("completed", QueueStatus::Completed),
            ("failed", QueueStatus::Failed),
            ("warning", QueueStatus::Warning),
            ("delay", QueueStatus::Delay),
            (
                "downloadClientUnavailable",
                QueueStatus::DownloadClientUnavailable,
            ),
            ("fallback", QueueStatus::Fallback),
        ],
        &QueueStatus::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn rejection_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("permanent", RejectionType::Permanent),
            ("temporary", RejectionType::Temporary),
        ],
        &RejectionType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn release_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("unknown", ReleaseType::Unknown),
            ("singleEpisode", ReleaseType::SingleEpisode),
            ("multiEpisode", ReleaseType::MultiEpisode),
            ("seasonPack", ReleaseType::SeasonPack),
        ],
        &ReleaseType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn rescan_after_refresh_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("always", RescanAfterRefreshType::Always),
            ("afterManual", RescanAfterRefreshType::AfterManual),
            ("never", RescanAfterRefreshType::Never),
        ],
        &RescanAfterRefreshType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn runtime_mode_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("console", RuntimeMode::Console),
            ("service", RuntimeMode::Service),
            ("tray", RuntimeMode::Tray),
        ],
        &RuntimeMode::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn season_pack_upgrade_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("all", SeasonPackUpgradeType::All),
            ("threshold", SeasonPackUpgradeType::Threshold),
            ("any", SeasonPackUpgradeType::Any),
        ],
        &SeasonPackUpgradeType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn series_status_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("continuing", SeriesStatusType::Continuing),
            ("ended", SeriesStatusType::Ended),
            ("upcoming", SeriesStatusType::Upcoming),
            ("deleted", SeriesStatusType::Deleted),
        ],
        &SeriesStatusType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn series_types_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("standard", SeriesTypes::Standard),
            ("daily", SeriesTypes::Daily),
            ("anime", SeriesTypes::Anime),
        ],
        &SeriesTypes::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn sort_direction_keeps_known_values_and_rejects_unknown_ones() {
    assert_closed_round_trips(&[
        ("default", SortDirection::Default),
        ("ascending", SortDirection::Ascending),
        ("descending", SortDirection::Descending),
    ]);
}

#[test]
fn tag_existing_type_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("none", TagExistingType::None),
            ("add", TagExistingType::Add),
            ("sync", TagExistingType::Sync),
        ],
        &TagExistingType::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn tracked_download_state_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("downloading", TrackedDownloadState::Downloading),
            ("importBlocked", TrackedDownloadState::ImportBlocked),
            ("importPending", TrackedDownloadState::ImportPending),
            ("importing", TrackedDownloadState::Importing),
            ("imported", TrackedDownloadState::Imported),
            ("failedPending", TrackedDownloadState::FailedPending),
            ("failed", TrackedDownloadState::Failed),
            ("ignored", TrackedDownloadState::Ignored),
        ],
        &TrackedDownloadState::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn tracked_download_status_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("ok", TrackedDownloadStatus::Ok),
            ("warning", TrackedDownloadStatus::Warning),
            ("error", TrackedDownloadStatus::Error),
        ],
        &TrackedDownloadStatus::Other(UNKNOWN.to_string()),
    );
}

#[test]
fn update_mechanism_keeps_known_values_and_preserves_unknown_ones() {
    assert_round_trips(
        &[
            ("builtIn", UpdateMechanism::BuiltIn),
            ("script", UpdateMechanism::Script),
            ("external", UpdateMechanism::External),
            ("apt", UpdateMechanism::Apt),
            ("docker", UpdateMechanism::Docker),
        ],
        &UpdateMechanism::Other(UNKNOWN.to_string()),
    );
}
