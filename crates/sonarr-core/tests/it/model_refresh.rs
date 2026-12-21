//! Round-trip tests for the fields and types the v3 API gained in Sonarr v5
//! (the upstream `develop` spec): develop-shaped bodies fill the new fields
//! and re-serialize them under the same keys, and 2024-shaped bodies without
//! them re-serialize without emitting any of them.

use crate::common::{fixture, ids};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sonarr_core::models;

/// Deserializes `sample` as `T`, asserts that re-serializing it emits each of
/// `keys` with the value `sample` gave it, and returns the model. An explicit
/// `null` reads as absent, so it is expected to be left out.
#[expect(
    clippy::unwrap_used,
    reason = "a fixture the test wrote itself always round-trips through serde"
)]
fn assert_keys_round_trip<T>(sample: &Value, keys: &[&str]) -> T
where
    T: DeserializeOwned + Serialize,
{
    let model: T = serde_json::from_value(sample.clone()).unwrap();
    let out = serde_json::to_value(&model).unwrap();
    for key in keys {
        let expected = without_nulls(sample[key].clone());
        assert_eq!(
            out.get(key),
            (!expected.is_null()).then_some(&expected),
            "{key}"
        );
    }
    model
}

/// `value` with every `null` object member removed.
fn without_nulls(value: Value) -> Value {
    match value {
        Value::Object(object) => object
            .into_iter()
            .filter(|(_, member)| !member.is_null())
            .map(|(key, member)| (key, without_nulls(member)))
            .collect(),
        Value::Array(items) => items.into_iter().map(without_nulls).collect(),
        other @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_)) => other,
    }
}

/// `sample` with every member of `members` set on it.
fn with(mut sample: Value, members: Value) -> Value {
    if let (Some(object), Value::Object(members)) = (sample.as_object_mut(), members) {
        object.extend(members);
    }
    sample
}

/// `sample` without the members named in `keys`.
fn without(mut sample: Value, keys: &[&str]) -> Value {
    if let Some(object) = sample.as_object_mut() {
        object.retain(|key, _| !keys.contains(&key.as_str()));
    }
    sample
}

/// The v3 fixture `name` with every member of `members` set on it.
fn fixture_with(name: &str, members: Value) -> Value {
    with(fixture("v3", name), members)
}

/// The WEBDL-1080p item of the v3 `quality_profile` fixture.
fn quality_profile_item() -> Value {
    fixture("v3", "quality_profile")
        .pointer("/items/1")
        .cloned()
        .unwrap_or_default()
}

/// Deserializes `sample` as `T` and serializes it straight back.
#[expect(
    clippy::unwrap_used,
    reason = "a fixture the test wrote itself always round-trips through serde"
)]
fn reserialize<T>(sample: &Value) -> Value
where
    T: DeserializeOwned + Serialize,
{
    let model: T = serde_json::from_value(sample.clone()).unwrap();
    serde_json::to_value(&model).unwrap()
}

/// A `Language` with Sonarr's `id` and `name`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "builds the model's optional field value directly"
)]
fn language(id: i32, name: &str) -> Option<models::Language> {
    Some(models::Language {
        id: Some(id),
        name: Some(name.to_string()),
        ..models::Language::default()
    })
}

/// `Some(value)` for an optional string field.
#[expect(
    clippy::unnecessary_wraps,
    reason = "mirrors the model's optional field"
)]
fn text(value: &str) -> Option<String> {
    Some(value.to_string())
}

#[test]
fn series_develop_fields_round_trip() {
    let sample = fixture_with(
        "series",
        json!({
            "language": { "id": 1, "name": "English" },
            "originalTitle": "Shōgun",
            "cleanOriginalTitle": "shogun",
            "pendingPath": "/tv-archive/Shogun (2024)",
            "seasonType": "official",
            "folders": [
                { "language": { "id": 1, "name": "English" }, "folder": "/tv/Shogun (2024)" }
            ],
            "seasonTypes": [
                { "name": "Aired Order", "type": "official", "seasonNumbers": [1, 2], "episodeCount": 10 },
                { "name": "DVD Order", "type": "dvd", "seasonNumbers": [1], "episodeCount": 10 }
            ],
            "translations": [
                { "language": { "id": 8, "name": "Japanese" }, "title": "将軍", "overview": null }
            ]
        }),
    );
    let series: models::SeriesResource = assert_keys_round_trip(
        &sample,
        &[
            "language",
            "originalTitle",
            "cleanOriginalTitle",
            "pendingPath",
            "seasonType",
            "folders",
            "seasonTypes",
            "translations",
        ],
    );
    assert_eq!(series.language, language(1, "English"));
    assert_eq!(series.original_title, text("Shōgun"));
    assert_eq!(series.clean_original_title, text("shogun"));
    assert_eq!(series.pending_path, text("/tv-archive/Shogun (2024)"));
    assert_eq!(series.season_type, text("official"));
    assert_eq!(
        series.folders,
        Some(vec![models::SeriesFolderResource {
            language: language(1, "English"),
            folder: text("/tv/Shogun (2024)"),
            ..models::SeriesFolderResource::default()
        }])
    );
    assert_eq!(
        series.season_types,
        Some(vec![
            models::SeasonTypeResource {
                name: text("Aired Order"),
                r#type: text("official"),
                season_numbers: Some(vec![1, 2]),
                episode_count: Some(10),
                ..models::SeasonTypeResource::default()
            },
            models::SeasonTypeResource {
                name: text("DVD Order"),
                r#type: text("dvd"),
                season_numbers: Some(vec![1]),
                episode_count: Some(10),
                ..models::SeasonTypeResource::default()
            },
        ])
    );
    assert_eq!(
        series.translations,
        Some(vec![models::SeriesTranslationResource {
            language: language(8, "Japanese"),
            title: text("将軍"),
            overview: None,
            ..models::SeriesTranslationResource::default()
        }])
    );
    assert!(series.extra.is_empty());
}

#[test]
fn season_develop_fields_round_trip() {
    let sample = json!({ "seasonNumber": 1, "monitored": true, "title": "Book One" });
    let season: models::SeasonResource = assert_keys_round_trip(&sample, &["title"]);
    assert_eq!(season.title, text("Book One"));
    assert!(season.extra.is_empty());
}

#[test]
fn media_management_develop_fields_round_trip() {
    let sample = fixture_with(
        "media_management_config",
        json!({
            "seasonPackUpgrade": "threshold",
            "seasonPackUpgradeThreshold": 75.0,
            "skipFreeSpaceCheckWhenGrabbing": true,
            "userRejectedExtensions": ".exe,.lnk"
        }),
    );
    let cfg: models::MediaManagementConfigResource = assert_keys_round_trip(
        &sample,
        &[
            "seasonPackUpgrade",
            "seasonPackUpgradeThreshold",
            "skipFreeSpaceCheckWhenGrabbing",
            "userRejectedExtensions",
        ],
    );
    assert_eq!(
        cfg.season_pack_upgrade,
        Some(models::SeasonPackUpgradeType::Threshold)
    );
    assert_eq!(cfg.season_pack_upgrade_threshold, Some(75.0));
    assert_eq!(cfg.skip_free_space_check_when_grabbing, Some(true));
    assert_eq!(cfg.user_rejected_extensions, text(".exe,.lnk"));
    assert!(cfg.extra.is_empty());
}

#[test]
fn integral_season_pack_upgrade_threshold_parses_as_f64() {
    let cfg: models::MediaManagementConfigResource =
        serde_json::from_value(json!({ "seasonPackUpgradeThreshold": 75 })).unwrap();
    assert_eq!(cfg.season_pack_upgrade_threshold, Some(75.0));
}

#[test]
fn host_config_develop_fields_round_trip() {
    let sample = fixture_with(
        "host_config",
        json!({
            "authenticationMethod": "oidc",
            "allowedHosts": "sonarr.example.com",
            "trustedNetworks": "10.0.0.0/8,192.168.1.0/24",
            "sslKeyPath": "/config/ssl/sonarr.key",
            "oidcAuthority": "https://auth.example.com/application/o/sonarr/",
            "oidcClientId": "sonarr",
            "oidcClientSecret": "s3cr3t-client-secret",
            "oidcUserIdentifier": "preferred_username",
            "oidcScopes": "openid profile email"
        }),
    );
    let cfg: models::HostConfigResource = assert_keys_round_trip(
        &sample,
        &[
            "allowedHosts",
            "trustedNetworks",
            "sslKeyPath",
            "oidcAuthority",
            "oidcClientId",
            "oidcClientSecret",
            "oidcUserIdentifier",
            "oidcScopes",
        ],
    );
    assert_eq!(cfg.allowed_hosts, text("sonarr.example.com"));
    assert_eq!(cfg.trusted_networks, text("10.0.0.0/8,192.168.1.0/24"));
    assert_eq!(cfg.ssl_key_path, text("/config/ssl/sonarr.key"));
    assert_eq!(
        cfg.oidc_authority,
        text("https://auth.example.com/application/o/sonarr/")
    );
    assert_eq!(cfg.oidc_client_id, text("sonarr"));
    assert_eq!(cfg.oidc_client_secret, text("s3cr3t-client-secret"));
    assert_eq!(cfg.oidc_user_identifier, text("preferred_username"));
    assert_eq!(cfg.oidc_scopes, text("openid profile email"));
    assert!(cfg.extra.is_empty());
}

#[test]
fn release_profile_develop_fields_round_trip() {
    let sample = fixture_with(
        "release_profile",
        json!({
            "excludedTags": [2, 5],
            "airDateRestriction": true,
            "airDateGracePeriod": 14,
            "allowSeasonPackWithoutAllEpisodesAired": false
        }),
    );
    let profile: models::ReleaseProfileResource = assert_keys_round_trip(
        &sample,
        &[
            "excludedTags",
            "airDateRestriction",
            "airDateGracePeriod",
            "allowSeasonPackWithoutAllEpisodesAired",
        ],
    );
    assert_eq!(profile.excluded_tags, Some(ids([2, 5])));
    assert_eq!(profile.air_date_restriction, Some(true));
    assert_eq!(profile.air_date_grace_period, Some(14));
    assert_eq!(
        profile.allow_season_pack_without_all_episodes_aired,
        Some(false)
    );
    assert!(profile.extra.is_empty());
}

#[test]
fn quality_profile_quality_item_develop_fields_round_trip() {
    let sample = with(
        quality_profile_item(),
        json!({ "minSize": 4.5, "maxSize": 1000.0, "preferredSize": null }),
    );
    let item: models::QualityProfileQualityItemResource =
        assert_keys_round_trip(&sample, &["minSize", "maxSize", "preferredSize"]);
    assert_eq!(item.min_size, Some(4.5));
    assert_eq!(item.max_size, Some(1000.0));
    assert_eq!(item.preferred_size, None);
    assert!(item.extra.is_empty());
}

#[test]
fn import_list_develop_fields_round_trip() {
    let sample = fixture_with(
        "import_list_trakt",
        json!({
            "tagExisting": "sync",
            "language": { "id": 1, "name": "English" }
        }),
    );
    let list: models::ImportListResource =
        assert_keys_round_trip(&sample, &["tagExisting", "language"]);
    assert_eq!(list.tag_existing, Some(models::TagExistingType::Sync));
    assert_eq!(list.language, language(1, "English"));
    assert!(list.extra.is_empty());
}

#[test]
fn import_list_bulk_develop_fields_round_trip() {
    let sample = json!({ "ids": [3, 4], "tags": [1], "applyTags": "add", "tagExisting": "add" });
    let bulk: models::ImportListBulkResource = assert_keys_round_trip(&sample, &["tagExisting"]);
    assert_eq!(bulk.tag_existing, Some(models::TagExistingType::Add));
    assert!(bulk.extra.is_empty());
}

#[test]
fn indexer_bulk_develop_fields_round_trip() {
    let sample =
        json!({ "ids": [1, 2], "enableRss": true, "seasonSearchMaximumSingleEpisodeAge": 7 });
    let bulk: models::IndexerBulkResource =
        assert_keys_round_trip(&sample, &["seasonSearchMaximumSingleEpisodeAge"]);
    assert_eq!(bulk.season_search_maximum_single_episode_age, Some(7));
    assert!(bulk.extra.is_empty());
}

#[test]
fn release_develop_fields_round_trip() {
    let sample = fixture_with(
        "release",
        json!({
            "title": "Shogun.2024.S01-S02.1080p.WEB-DL.DDP5.1.H.264",
            "fullSeason": true,
            "seasonNumbers": [1, 2]
        }),
    );
    let release: models::ReleaseResource = assert_keys_round_trip(&sample, &["seasonNumbers"]);
    assert_eq!(release.season_numbers, Some(vec![1, 2]));
    assert!(release.extra.is_empty());
}

#[test]
fn root_folder_develop_fields_round_trip() {
    let sample = fixture_with(
        "root_folder",
        json!({ "totalSpace": 8_001_563_222_016_i64 }),
    );
    let folder: models::RootFolderResource = assert_keys_round_trip(&sample, &["totalSpace"]);
    assert_eq!(folder.total_space, Some(8_001_563_222_016));
    assert!(folder.extra.is_empty());
}

#[test]
fn series_editor_develop_fields_round_trip() {
    let sample = json!({
        "seriesIds": [12, 14],
        "monitored": true,
        "language": { "id": 4, "name": "German" }
    });
    let editor: models::SeriesEditorResource = assert_keys_round_trip(&sample, &["language"]);
    assert_eq!(editor.language, language(4, "German"));
    assert!(editor.extra.is_empty());
}

#[test]
fn system_develop_fields_round_trip() {
    let sample = fixture_with(
        "system_status",
        json!({ "version": "5.0.0.2541", "isContainerized": true }),
    );
    let status: models::SystemResource = assert_keys_round_trip(&sample, &["isContainerized"]);
    assert_eq!(status.is_containerized, Some(true));
    assert!(status.extra.is_empty());
}

#[test]
fn tag_details_develop_fields_round_trip() {
    let sample = fixture_with("tag_detail", json!({ "excludedReleaseProfileIds": [4, 7] }));
    let details: models::TagDetailsResource =
        assert_keys_round_trip(&sample, &["excludedReleaseProfileIds"]);
    assert_eq!(details.excluded_release_profile_ids, Some(ids([4, 7])));
    assert!(details.extra.is_empty());
}

#[test]
fn ui_config_develop_fields_round_trip() {
    let sample = fixture_with("ui_config", json!({ "timeZone": "Europe/Berlin" }));
    let cfg: models::UiConfigResource = assert_keys_round_trip(&sample, &["timeZone"]);
    assert_eq!(cfg.time_zone, text("Europe/Berlin"));
    assert!(cfg.extra.is_empty());
}

/// A model name, its [`reserialize`] function, a 2024-shaped sample, and the
/// develop-spec keys the sample leaves out.
type PreDevelopCase = (
    &'static str,
    fn(&Value) -> Value,
    Value,
    &'static [&'static str],
);

/// Asserts each sample round-trips unchanged and never gains its develop keys.
fn assert_round_trips_without_develop_keys(cases: &[PreDevelopCase]) {
    for (model, reserialize, sample, new_keys) in cases {
        let out = reserialize(sample);
        for key in *new_keys {
            assert!(out.get(key).is_none(), "{model} emitted {key}");
        }
        assert_eq!(&out, sample, "{model}");
    }
}

#[test]
fn series_and_config_models_without_develop_keys_round_trip_without_emitting_them() {
    assert_round_trips_without_develop_keys(&[
        (
            "SeriesResource",
            reserialize::<models::SeriesResource>,
            fixture("v3", "series"),
            &[
                "language",
                "originalTitle",
                "cleanOriginalTitle",
                "pendingPath",
                "seasonType",
                "folders",
                "seasonTypes",
                "translations",
            ],
        ),
        (
            "SeasonResource",
            reserialize::<models::SeasonResource>,
            json!({ "seasonNumber": 1, "monitored": true }),
            &["title"],
        ),
        (
            "MediaManagementConfigResource",
            reserialize::<models::MediaManagementConfigResource>,
            fixture("v3", "media_management_config"),
            &[
                "seasonPackUpgrade",
                "seasonPackUpgradeThreshold",
                "skipFreeSpaceCheckWhenGrabbing",
                "userRejectedExtensions",
            ],
        ),
        (
            "HostConfigResource",
            reserialize::<models::HostConfigResource>,
            without(
                fixture("v3", "host_config"),
                &["allowedHosts", "trustedNetworks"],
            ),
            &[
                "allowedHosts",
                "trustedNetworks",
                "sslKeyPath",
                "oidcAuthority",
                "oidcClientId",
                "oidcClientSecret",
                "oidcUserIdentifier",
                "oidcScopes",
            ],
        ),
    ]);
}

#[test]
fn profile_and_provider_models_without_develop_keys_round_trip_without_emitting_them() {
    assert_round_trips_without_develop_keys(&[
        (
            "ReleaseProfileResource",
            reserialize::<models::ReleaseProfileResource>,
            // An id of 0 reads as absent, so it is not written back.
            without(fixture("v3", "release_profile"), &["indexerId"]),
            &[
                "excludedTags",
                "airDateRestriction",
                "airDateGracePeriod",
                "allowSeasonPackWithoutAllEpisodesAired",
            ],
        ),
        (
            "QualityProfileQualityItemResource",
            reserialize::<models::QualityProfileQualityItemResource>,
            quality_profile_item(),
            &["minSize", "maxSize", "preferredSize"],
        ),
        (
            "ImportListResource",
            reserialize::<models::ImportListResource>,
            fixture("v3", "import_list_trakt"),
            &["tagExisting", "language"],
        ),
        (
            "ImportListBulkResource",
            reserialize::<models::ImportListBulkResource>,
            json!({ "ids": [3, 4], "tags": [1], "applyTags": "add" }),
            &["tagExisting"],
        ),
        (
            "IndexerBulkResource",
            reserialize::<models::IndexerBulkResource>,
            json!({ "ids": [1, 2], "enableRss": true }),
            &["seasonSearchMaximumSingleEpisodeAge"],
        ),
        (
            "ReleaseResource",
            reserialize::<models::ReleaseResource>,
            fixture("v3", "release"),
            &["seasonNumbers"],
        ),
    ]);
}

#[test]
fn system_models_without_develop_keys_round_trip_without_emitting_them() {
    assert_round_trips_without_develop_keys(&[
        (
            "RootFolderResource",
            reserialize::<models::RootFolderResource>,
            fixture("v3", "root_folder"),
            &["totalSpace"],
        ),
        (
            "SeriesEditorResource",
            reserialize::<models::SeriesEditorResource>,
            json!({ "seriesIds": [12, 14], "monitored": true }),
            &["language"],
        ),
        (
            "SystemResource",
            reserialize::<models::SystemResource>,
            fixture("v3", "system_status"),
            &["isContainerized"],
        ),
        (
            "TagDetailsResource",
            reserialize::<models::TagDetailsResource>,
            fixture("v3", "tag_detail"),
            &["excludedReleaseProfileIds"],
        ),
        (
            "UiConfigResource",
            reserialize::<models::UiConfigResource>,
            fixture("v3", "ui_config"),
            &["timeZone"],
        ),
    ]);
}

#[test]
fn season_type_resource_round_trips() {
    let sample = json!({
        "name": "Absolute Order",
        "type": "absolute",
        "seasonNumbers": [1],
        "episodeCount": 1155
    });
    let season_type: models::SeasonTypeResource = serde_json::from_value(sample.clone()).unwrap();
    assert_eq!(
        season_type,
        models::SeasonTypeResource {
            name: text("Absolute Order"),
            r#type: text("absolute"),
            season_numbers: Some(vec![1]),
            episode_count: Some(1155),
            ..models::SeasonTypeResource::default()
        }
    );
    assert_eq!(serde_json::to_value(&season_type).unwrap(), sample);
}

#[test]
fn series_folder_resource_round_trips() {
    let sample = json!({
        "language": { "id": 2, "name": "French" },
        "folder": "/tv/fr/Le Bureau des Légendes (2015)"
    });
    let folder: models::SeriesFolderResource = serde_json::from_value(sample.clone()).unwrap();
    assert_eq!(
        folder,
        models::SeriesFolderResource {
            language: language(2, "French"),
            folder: text("/tv/fr/Le Bureau des Légendes (2015)"),
            ..models::SeriesFolderResource::default()
        }
    );
    assert_eq!(serde_json::to_value(&folder).unwrap(), sample);
}

#[test]
fn series_translation_resource_round_trips() {
    let sample = json!({
        "language": { "id": 4, "name": "German" },
        "title": "Haus des Geldes",
        "overview": "Acht Diebe nehmen in der Banknotendruckerei Spaniens Geiseln."
    });
    let translation: models::SeriesTranslationResource =
        serde_json::from_value(sample.clone()).unwrap();
    assert_eq!(
        translation,
        models::SeriesTranslationResource {
            language: language(4, "German"),
            title: text("Haus des Geldes"),
            overview: text("Acht Diebe nehmen in der Banknotendruckerei Spaniens Geiseln."),
            ..models::SeriesTranslationResource::default()
        }
    );
    assert_eq!(serde_json::to_value(&translation).unwrap(), sample);
}

#[test]
fn api_info_resource_round_trips() {
    let sample = json!({ "current": "v5", "deprecated": ["v3"] });
    let info: models::ApiInfoResource = serde_json::from_value(sample.clone()).unwrap();
    assert_eq!(
        info,
        models::ApiInfoResource {
            current: text("v5"),
            deprecated: Some(vec!["v3".to_string()]),
            ..models::ApiInfoResource::default()
        }
    );
    assert_eq!(serde_json::to_value(&info).unwrap(), sample);
}
