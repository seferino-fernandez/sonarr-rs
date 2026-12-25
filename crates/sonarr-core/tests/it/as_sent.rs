//! Every model writes back what it read: the same keys with the same values.

use crate::common::FIXTURES;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sonarr_core::models::*;

/// How a model reads and rewrites a fixture.
type Rewrite = fn(Value) -> serde_json::Result<Value>;

/// `sent` read as `T` and serialized again.
fn rewrite<T: DeserializeOwned + Serialize>(sent: Value) -> serde_json::Result<Value> {
    serde_json::to_value(serde_json::from_value::<T>(sent)?)
}

/// Each response fixture and the model that reads it.
const MODELS: &[(&str, Rewrite)] = &[
    ("v3/api_info_v3_current", rewrite::<ApiInfoResource>),
    ("v3/api_info_v5_current", rewrite::<ApiInfoResource>),
    ("v3/auto_tagging", rewrite::<AutoTaggingResource>),
    ("v3/backup", rewrite::<BackupResource>),
    (
        "v3/blocklist_page",
        rewrite::<BlocklistResourcePagingResource>,
    ),
    ("v3/calendar", rewrite::<Vec<EpisodeResource>>),
    (
        "v3/command_manual_import_queued",
        rewrite::<CommandResource>,
    ),
    ("v3/command_queued", rewrite::<CommandResource>),
    ("v3/command_rss_sync", rewrite::<CommandResource>),
    ("v3/custom_format", rewrite::<CustomFormatResource>),
    ("v3/delay_profile", rewrite::<DelayProfileResource>),
    ("v3/disk_space", rewrite::<DiskSpaceResource>),
    ("v3/download_client", rewrite::<DownloadClientResource>),
    (
        "v3/download_client_config",
        rewrite::<DownloadClientConfigResource>,
    ),
    ("v3/episode", rewrite::<EpisodeResource>),
    ("v3/episode_file", rewrite::<EpisodeFileResource>),
    ("v3/health", rewrite::<Vec<HealthResource>>),
    ("v3/history_page", rewrite::<HistoryResourcePagingResource>),
    ("v3/history_record", rewrite::<HistoryResource>),
    ("v3/host_config", rewrite::<HostConfigResource>),
    ("v3/import_list_config", rewrite::<ImportListConfigResource>),
    (
        "v3/import_list_exclusion",
        rewrite::<ImportListExclusionResource>,
    ),
    (
        "v3/import_list_exclusion_page",
        rewrite::<ImportListExclusionResourcePagingResource>,
    ),
    ("v3/import_list_schema", rewrite::<Vec<ImportListResource>>),
    ("v3/import_list_trakt", rewrite::<ImportListResource>),
    ("v3/indexer", rewrite::<IndexerResource>),
    ("v3/indexer_config", rewrite::<IndexerConfigResource>),
    ("v3/indexer_flags", rewrite::<Vec<IndexerFlagResource>>),
    ("v3/language_profile", rewrite::<LanguageProfileResource>),
    ("v3/languages", rewrite::<Vec<LanguageResource>>),
    ("v3/log_file", rewrite::<LogFileResource>),
    ("v3/log_page", rewrite::<LogResourcePagingResource>),
    (
        "v3/manual_import_candidate",
        rewrite::<ManualImportResource>,
    ),
    (
        "v3/manual_import_reprocessed",
        rewrite::<ManualImportResource>,
    ),
    (
        "v3/media_management_config",
        rewrite::<MediaManagementConfigResource>,
    ),
    ("v3/metadata", rewrite::<MetadataResource>),
    ("v3/naming_config", rewrite::<NamingConfigResource>),
    ("v3/naming_examples", rewrite::<NamingExampleResource>),
    ("v3/notification", rewrite::<NotificationResource>),
    ("v3/parse", rewrite::<ParseResource>),
    ("v3/provider_list_good_bad", rewrite::<Vec<IndexerResource>>),
    ("v3/provider_with_secret", rewrite::<IndexerResource>),
    (
        "v3/quality_definition_limits",
        rewrite::<QualityDefinitionLimitsResource>,
    ),
    (
        "v3/quality_definitions",
        rewrite::<Vec<QualityDefinitionResource>>,
    ),
    ("v3/quality_profile", rewrite::<QualityProfileResource>),
    ("v3/queue_page", rewrite::<QueueResourcePagingResource>),
    ("v3/queue_status", rewrite::<QueueStatusResource>),
    ("v3/release", rewrite::<ReleaseResource>),
    ("v3/release_grab", rewrite::<ReleaseResource>),
    ("v3/release_profile", rewrite::<ReleaseProfileResource>),
    (
        "v3/remote_path_mapping",
        rewrite::<RemotePathMappingResource>,
    ),
    ("v3/rename_preview", rewrite::<Vec<RenameEpisodeResource>>),
    ("v3/root_folder", rewrite::<RootFolderResource>),
    ("v3/series", rewrite::<SeriesResource>),
    ("v3/system_status", rewrite::<SystemResource>),
    ("v3/tag", rewrite::<TagResource>),
    ("v3/tag_detail", rewrite::<TagDetailsResource>),
    ("v3/task", rewrite::<TaskResource>),
    ("v3/ui_config", rewrite::<UiConfigResource>),
    ("v3/update", rewrite::<UpdateResource>),
    #[cfg(feature = "v5")]
    ("v5/history_record", rewrite::<HistoryResource>),
    #[cfg(feature = "v5")]
    ("v5/release_decision", rewrite::<v5::ReleaseResource>),
    #[cfg(feature = "v5")]
    ("v5/season", rewrite::<SeasonResource>),
    #[cfg(feature = "v5")]
    ("v5/statistics", rewrite::<StatisticsResource>),
];

/// Fixtures the client reshapes rather than passing on: `testall` answers get
/// their provider's name filled in.
const RESHAPED: &[&str] = &["v3/provider_test_all_mixed"];

/// Where `written` differs from `sent`, by JSON path.
///
/// Numbers are compared by value, because `8.0` and `8` are the same number.
/// A `null` may be left out: Sonarr's serializer never writes one for a
/// property.
fn differences(sent: &Value, written: &Value, path: &str, found: &mut Vec<String>) {
    match (sent, written) {
        (Value::Object(sent), Value::Object(written)) => {
            for (key, value) in sent {
                let path = format!("{path}.{key}");
                match written.get(key) {
                    Some(written) => differences(value, written, &path, found),
                    None if value.is_null() => {}
                    None => found.push(format!("{path}: {value} was dropped")),
                }
            }
            for key in written.keys().filter(|key| !sent.contains_key(*key)) {
                found.push(format!("{path}.{key} was added"));
            }
        }
        (Value::Array(sent), Value::Array(written)) if sent.len() == written.len() => {
            for (index, (from, to)) in sent.iter().zip(written).enumerate() {
                differences(from, to, &format!("{path}[{index}]"), found);
            }
        }
        (Value::Number(sent), Value::Number(written)) if sent.as_f64() == written.as_f64() => {}
        _ if sent == written => {}
        _ => found.push(format!("{path}: {sent} became {written}")),
    }
}

#[test]
fn every_model_writes_back_what_it_read() {
    let mut found = Vec::new();
    for (name, rewrite) in MODELS {
        let text = std::fs::read_to_string(format!("{FIXTURES}/{name}.json")).unwrap();
        let sent: Value = serde_json::from_str(&text).unwrap();
        let written = rewrite(sent.clone()).unwrap();
        differences(&sent, &written, name, &mut found);
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn every_response_fixture_is_checked() {
    let versions: &[&str] = if cfg!(feature = "v5") {
        &["v3", "v5"]
    } else {
        &["v3"]
    };
    for version in versions {
        for entry in std::fs::read_dir(format!("{FIXTURES}/{version}")).unwrap() {
            let file = entry.unwrap().file_name().into_string().unwrap();
            let name = format!("{version}/{}", file.trim_end_matches(".json"));
            assert!(
                MODELS.iter().any(|(model, _)| *model == name) || RESHAPED.contains(&name.as_str()),
                "{name} is not checked"
            );
        }
    }
}

/// Decimal fields write a whole number as Sonarr does, without `.0`.
#[test]
fn whole_numbers_in_decimal_fields_stay_whole() {
    let queue = json!({"id": 1, "size": 3_173_745_950_i64, "sizeleft": 0});
    let written = rewrite::<QueueResource>(queue.clone()).unwrap();
    assert_eq!(written.to_string(), queue.to_string());
    // Except a rating, which Sonarr sends as `8.0` but `0` when unset.
    for ratings in [
        json!({"value": 7.8}),
        json!({"value": 8.0}),
        json!({"value": 0}),
    ] {
        assert_eq!(rewrite::<Ratings>(ratings.clone()).unwrap(), ratings);
    }
    let episode = json!({"specialAbsoluteEpisodeNumbers": [1, 1.5]});
    assert_eq!(
        rewrite::<ParsedEpisodeInfo>(episode).unwrap()["specialAbsoluteEpisodeNumbers"].to_string(),
        "[1,1.5]"
    );
}
