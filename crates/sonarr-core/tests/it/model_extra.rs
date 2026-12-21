//! Round-trip tests for the models' flattened `extra` catch-all map.

use crate::common::{client_for, id, ids, memory};
use serde_json::{Value, json};
use sonarr_core::testing::{InMemory, RecordedBody};
use sonarr_core::{Method, models};

/// A quality profile carrying only keys the models type: a plain item, and a
/// group item with a quality item nested in its `items`.
const QUALITY_PROFILE_TYPED: &str = r#"{"id":4,"name":"HD-1080p","upgradeAllowed":true,"cutoff":1000,"items":[{"quality":{"id":1,"name":"SDTV","source":"television","resolution":480},"items":[],"allowed":false},{"id":1000,"name":"WEB 1080p","items":[{"quality":{"id":3,"name":"WEBDL-1080p","source":"web","resolution":1080},"items":[],"allowed":true}],"allowed":true}],"minFormatScore":0,"cutoffFormatScore":0,"minUpgradeFormatScore":1,"formatItems":[{"format":2,"name":"x265","score":10}]}"#;

/// The media-management config singleton carrying only typed keys.
const MEDIA_MANAGEMENT_TYPED: &str = r#"{"id":1,"autoUnmonitorPreviouslyDownloadedEpisodes":false,"recycleBin":"","recycleBinCleanupDays":7,"downloadPropersAndRepacks":"preferAndUpgrade","createEmptySeriesFolders":false,"deleteEmptyFolders":false,"fileDate":"none","rescanAfterRefresh":"always","setPermissionsLinux":false,"chmodFolder":"755","chownGroup":"","episodeTitleRequired":"always","skipFreeSpaceCheckWhenImporting":false,"minimumFreeSpaceWhenImporting":100,"copyUsingHardlinks":true,"useScriptImport":false,"scriptImportPath":"","importExtraFiles":false,"extraFileExtensions":"srt,nfo","enableMediaInfo":true}"#;

/// A release profile carrying only typed keys.
const RELEASE_PROFILE_TYPED: &str = r#"{"id":2,"name":"No CAM","enabled":true,"required":["x265"],"ignored":["CAM","TS"],"indexerId":5,"tags":[1,3]}"#;

/// `QUALITY_PROFILE_TYPED` re-serialized with only its typed fields, captured
/// from a real run.
const QUALITY_PROFILE_GOLDEN: &str = r#"{"id":4,"name":"HD-1080p","upgradeAllowed":true,"cutoff":1000,"items":[{"quality":{"id":1,"name":"SDTV","source":"television","resolution":480},"items":[],"allowed":false},{"id":1000,"name":"WEB 1080p","items":[{"quality":{"id":3,"name":"WEBDL-1080p","source":"web","resolution":1080},"items":[],"allowed":true}],"allowed":true}],"minFormatScore":0,"cutoffFormatScore":0,"minUpgradeFormatScore":1,"formatItems":[{"format":2,"name":"x265","score":10}]}"#;

/// `MEDIA_MANAGEMENT_TYPED` re-serialized with only its typed fields, captured
/// from a real run.
const MEDIA_MANAGEMENT_GOLDEN: &str = r#"{"id":1,"autoUnmonitorPreviouslyDownloadedEpisodes":false,"recycleBin":"","recycleBinCleanupDays":7,"downloadPropersAndRepacks":"preferAndUpgrade","createEmptySeriesFolders":false,"deleteEmptyFolders":false,"fileDate":"none","rescanAfterRefresh":"always","setPermissionsLinux":false,"chmodFolder":"755","chownGroup":"","episodeTitleRequired":"always","skipFreeSpaceCheckWhenImporting":false,"minimumFreeSpaceWhenImporting":100,"copyUsingHardlinks":true,"useScriptImport":false,"scriptImportPath":"","importExtraFiles":false,"extraFileExtensions":"srt,nfo","enableMediaInfo":true}"#;

/// `RELEASE_PROFILE_TYPED` re-serialized with only its typed fields, captured
/// from a real run.
const RELEASE_PROFILE_GOLDEN: &str = r#"{"id":2,"name":"No CAM","enabled":true,"required":["x265"],"ignored":["CAM","TS"],"indexerId":5,"tags":[1,3]}"#;

/// Deserializes `fixture` as `T` and serializes it straight back.
#[expect(
    clippy::unwrap_used,
    reason = "a fixture the test wrote itself always round-trips through serde"
)]
fn reserialize<T>(fixture: &str) -> String
where
    T: serde::de::DeserializeOwned + serde::Serialize,
{
    let model: T = serde_json::from_str(fixture).unwrap();
    serde_json::to_string(&model).unwrap()
}

#[test]
fn quality_profile_typed_only_output_is_unchanged() {
    let out = reserialize::<models::QualityProfileResource>(QUALITY_PROFILE_TYPED);
    assert_eq!(out, QUALITY_PROFILE_GOLDEN);
    assert!(!out.contains("\"extra\""));
}

#[test]
fn media_management_typed_only_output_is_unchanged() {
    let out = reserialize::<models::MediaManagementConfigResource>(MEDIA_MANAGEMENT_TYPED);
    assert_eq!(out, MEDIA_MANAGEMENT_GOLDEN);
    assert!(!out.contains("\"extra\""));
}

#[test]
fn release_profile_typed_only_output_is_unchanged() {
    let out = reserialize::<models::ReleaseProfileResource>(RELEASE_PROFILE_TYPED);
    assert_eq!(out, RELEASE_PROFILE_GOLDEN);
    assert!(!out.contains("\"extra\""));
}

/// Inserts `key: value` into the object at JSON `pointer` within `body`.
#[expect(
    clippy::unwrap_used,
    reason = "every pointer the tests pass names an object in the fixture"
)]
fn insert_at(body: &mut Value, pointer: &str, key: &str, value: Value) {
    body.pointer_mut(pointer)
        .and_then(Value::as_object_mut)
        .unwrap()
        .insert(key.to_owned(), value);
}

/// The quality profile GET body: [`QUALITY_PROFILE_TYPED`] plus Sonarr v5's
/// typed per-item size limits on a plain item, a group item, and the quality
/// item nested in that group's `items`, and unknown keys on the profile and on
/// that nested item.
#[expect(clippy::unwrap_used, reason = "the fixture is a JSON object literal")]
fn quality_profile_body() -> Value {
    let mut body: Value = serde_json::from_str(QUALITY_PROFILE_TYPED).unwrap();
    insert_at(
        &mut body,
        "",
        "profileFutureSetting",
        json!({ "mode": "strict", "threshold": 3 }),
    );
    for (pointer, min, max, preferred) in [
        ("/items/0", 1.0, 100.0, 95.0),
        ("/items/1", 2.5, 400.0, 350.5),
        ("/items/1/items/0", 4.0, 1000.0, 900.0),
    ] {
        insert_at(&mut body, pointer, "minSize", json!(min));
        insert_at(&mut body, pointer, "maxSize", json!(max));
        insert_at(&mut body, pointer, "preferredSize", json!(preferred));
    }
    insert_at(
        &mut body,
        "/items/1/items/0",
        "itemFutureSetting",
        json!({ "codec": "av1", "bonus": 5 }),
    );
    body
}

/// Where [`quality_profile_body`] put its unknown keys.
const QUALITY_PROFILE_UNKNOWN: &[&str] = &[
    "/profileFutureSetting",
    "/items/1/items/0/itemFutureSetting",
];

/// The media-management GET body: [`MEDIA_MANAGEMENT_TYPED`] plus the typed
/// season-pack, grab-time free-space and rejected-extension settings Sonarr
/// v5 sends, and an unknown key.
#[expect(clippy::unwrap_used, reason = "the fixture is a JSON object literal")]
fn media_management_body() -> Value {
    let mut body: Value = serde_json::from_str(MEDIA_MANAGEMENT_TYPED).unwrap();
    insert_at(&mut body, "", "seasonPackUpgrade", json!("threshold"));
    // The field is typed `f64`, so an integral `75` from Sonarr re-serializes as `75.0`, which Sonarr's `double` accepts.
    insert_at(&mut body, "", "seasonPackUpgradeThreshold", json!(75.0));
    insert_at(&mut body, "", "skipFreeSpaceCheckWhenGrabbing", json!(true));
    insert_at(&mut body, "", "userRejectedExtensions", json!(".exe,.lnk"));
    insert_at(&mut body, "", "futureSetting", json!({ "enabled": true }));
    body
}

/// Where [`media_management_body`] put its unknown keys.
const MEDIA_MANAGEMENT_UNKNOWN: &[&str] = &["/futureSetting"];

/// The release profile GET body: [`RELEASE_PROFILE_TYPED`] plus the typed
/// excluded-tag and air-date settings Sonarr v5 sends, and an unknown key.
#[expect(clippy::unwrap_used, reason = "the fixture is a JSON object literal")]
fn release_profile_body() -> Value {
    let mut body: Value = serde_json::from_str(RELEASE_PROFILE_TYPED).unwrap();
    insert_at(&mut body, "", "excludedTags", json!([2, 5]));
    insert_at(&mut body, "", "airDateRestriction", json!(true));
    insert_at(&mut body, "", "airDateGracePeriod", json!(14));
    insert_at(
        &mut body,
        "",
        "allowSeasonPackWithoutAllEpisodesAired",
        json!(false),
    );
    insert_at(&mut body, "", "futureSetting", json!({ "enabled": true }));
    body
}

/// Where [`release_profile_body`] put its unknown keys.
const RELEASE_PROFILE_UNKNOWN: &[&str] = &["/futureSetting"];

/// The JSON body of the single PUT request `memory` recorded, which went
/// to `path`.
#[expect(
    clippy::panic,
    reason = "the test sends exactly one JSON PUT, so anything else is the assertion failing"
)]
fn put_body(memory: &InMemory, path: &str) -> Value {
    let puts: Vec<_> = memory
        .requests()
        .into_iter()
        .filter(|request| request.method == Method::PUT)
        .collect();
    let [put] = <[_; 1]>::try_from(puts).unwrap_or_else(|puts| panic!("one PUT: {puts:#?}"));
    assert_eq!(put.path, path);
    let RecordedBody::Json(body) = put.body else {
        panic!("a JSON body: {:?}", put.body);
    };
    body
}

/// Asserts each unknown key in `pointers` sits in `sent` where it sat in
/// `original`, with the same value.
#[expect(clippy::unwrap_used, reason = "a missing key is the assertion failing")]
fn assert_unknown_keys_kept(sent: &Value, original: &Value, pointers: &[&str]) {
    for pointer in pointers {
        let expected = original.pointer(pointer).unwrap();
        assert_eq!(sent.pointer(pointer), Some(expected), "{pointer}");
    }
}

#[tokio::test]
async fn quality_profile_get_then_update_keeps_unknown_keys() {
    let memory = memory();
    let body = quality_profile_body();
    memory.respond(Method::GET, "/api/v3/qualityprofile/{id}", 200, &body);
    memory.respond(Method::PUT, "/api/v3/qualityprofile/{id}", 200, &body);
    let client = client_for(&memory);

    let mut profile = client.quality_profiles().get(id(4)).await.unwrap();
    assert_eq!(serde_json::to_value(&profile).unwrap(), body);
    profile.upgrade_allowed = Some(false);
    client.quality_profiles().update(profile).await.unwrap();

    let sent = put_body(&memory, "/api/v3/qualityprofile/4");
    assert_unknown_keys_kept(&sent, &body, QUALITY_PROFILE_UNKNOWN);
    assert_eq!(sent["upgradeAllowed"], json!(false));
    let mut expected = body;
    insert_at(&mut expected, "", "upgradeAllowed", json!(false));
    assert_eq!(sent, expected);
}

#[tokio::test]
async fn quality_profile_from_body_update_keeps_unknown_keys() {
    let memory = memory();
    let body = quality_profile_body();
    memory.respond(Method::PUT, "/api/v3/qualityprofile/{id}", 200, &body);

    let mut profile: models::QualityProfileResource = serde_json::from_value(body.clone()).unwrap();
    profile.cutoff = Some(3);
    client_for(&memory)
        .quality_profiles()
        .update(profile)
        .await
        .unwrap();

    let sent = put_body(&memory, "/api/v3/qualityprofile/4");
    assert_unknown_keys_kept(&sent, &body, QUALITY_PROFILE_UNKNOWN);
    assert_eq!(sent["cutoff"], json!(3));
    let mut expected = body;
    insert_at(&mut expected, "", "cutoff", json!(3));
    assert_eq!(sent, expected);
}

#[tokio::test]
async fn media_management_get_then_set_keeps_unknown_keys() {
    let memory = memory();
    let body = media_management_body();
    memory.respond(Method::GET, "/api/v3/config/mediamanagement", 200, &body);
    memory.respond(
        Method::PUT,
        "/api/v3/config/mediamanagement/{id}",
        200,
        &body,
    );
    let client = client_for(&memory);

    let mut cfg = client
        .settings::<sonarr_core::client::settings::MediaManagement>()
        .get()
        .await
        .unwrap();
    assert_eq!(serde_json::to_value(&cfg).unwrap(), body);
    cfg.recycle_bin_cleanup_days = Some(14);
    client
        .settings::<sonarr_core::client::settings::MediaManagement>()
        .update(cfg)
        .await
        .unwrap();

    let sent = put_body(&memory, "/api/v3/config/mediamanagement/1");
    assert_unknown_keys_kept(&sent, &body, MEDIA_MANAGEMENT_UNKNOWN);
    assert_eq!(sent["recycleBinCleanupDays"], json!(14));
    let mut expected = body;
    insert_at(&mut expected, "", "recycleBinCleanupDays", json!(14));
    assert_eq!(sent, expected);
}

#[tokio::test]
async fn media_management_from_body_set_keeps_unknown_keys() {
    let memory = memory();
    let body = media_management_body();
    memory.respond(
        Method::PUT,
        "/api/v3/config/mediamanagement/{id}",
        200,
        &body,
    );

    let mut cfg: models::MediaManagementConfigResource =
        serde_json::from_value(body.clone()).unwrap();
    cfg.copy_using_hardlinks = Some(false);
    client_for(&memory)
        .settings::<sonarr_core::client::settings::MediaManagement>()
        .update(cfg)
        .await
        .unwrap();

    let sent = put_body(&memory, "/api/v3/config/mediamanagement/1");
    assert_unknown_keys_kept(&sent, &body, MEDIA_MANAGEMENT_UNKNOWN);
    assert_eq!(sent["copyUsingHardlinks"], json!(false));
    let mut expected = body;
    insert_at(&mut expected, "", "copyUsingHardlinks", json!(false));
    assert_eq!(sent, expected);
}

#[tokio::test]
async fn release_profile_get_then_update_keeps_unknown_keys() {
    let memory = memory();
    let body = release_profile_body();
    memory.respond(Method::GET, "/api/v3/releaseprofile/{id}", 200, &body);
    memory.respond(Method::PUT, "/api/v3/releaseprofile/{id}", 200, &body);
    let client = client_for(&memory);

    let mut profile = client.release_profiles().get(id(2)).await.unwrap();
    assert_eq!(serde_json::to_value(&profile).unwrap(), body);
    profile.enabled = Some(false);
    client.release_profiles().update(profile).await.unwrap();

    let sent = put_body(&memory, "/api/v3/releaseprofile/2");
    assert_unknown_keys_kept(&sent, &body, RELEASE_PROFILE_UNKNOWN);
    assert_eq!(sent["enabled"], json!(false));
    let mut expected = body;
    insert_at(&mut expected, "", "enabled", json!(false));
    assert_eq!(sent, expected);
}

#[tokio::test]
async fn release_profile_from_body_update_keeps_unknown_keys() {
    let memory = memory();
    let body = release_profile_body();
    memory.respond(Method::PUT, "/api/v3/releaseprofile/{id}", 200, &body);

    let mut profile: models::ReleaseProfileResource = serde_json::from_value(body.clone()).unwrap();
    profile.tags = Some(ids([1]));
    client_for(&memory)
        .release_profiles()
        .update(profile)
        .await
        .unwrap();

    let sent = put_body(&memory, "/api/v3/releaseprofile/2");
    assert_unknown_keys_kept(&sent, &body, RELEASE_PROFILE_UNKNOWN);
    assert_eq!(sent["tags"], json!([1]));
    let mut expected = body;
    insert_at(&mut expected, "", "tags", json!([1]));
    assert_eq!(sent, expected);
}

/// Whether `source` declares a `pub struct` with named fields whose
/// `#[derive(..)]` includes `Serialize, Deserialize`.
fn declares_serde_struct(source: &str) -> bool {
    // Tracks whether the attribute block directly above the current line
    // carries a serde derive.
    let mut serde_derive = false;
    for line in source.lines() {
        if line.starts_with("pub struct ") && line.ends_with(" {") && serde_derive {
            return true;
        }
        if line.starts_with("#[derive(") {
            serde_derive = line.contains("Serialize, Deserialize");
        } else if !line.starts_with("#[") && !line.starts_with("///") {
            serde_derive = false;
        }
    }
    false
}

#[test]
fn every_serde_model_declares_extra() {
    const ATTR: &str = "    #[serde(flatten, default)]";
    const FIELD: &str = "    pub extra: models::UnknownFields,";

    let models = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/models");
    // `models/v5/` holds the v5-only resources. It is read as source, so it is
    // checked whether or not the `v5` feature is enabled.
    let v5 = models.join("v5");
    let mut dirs = vec![(models, "")];
    if v5.is_dir() {
        dirs.push((v5, "v5/"));
    }
    let mut counted = Vec::new();
    for (dir, prefix) in dirs {
        for entry in std::fs::read_dir(dir).unwrap() {
            let file = entry.unwrap().path();
            if file.extension().is_none_or(|ext| ext != "rs") {
                continue;
            }
            let name = format!("{prefix}{}", file.file_name().unwrap().to_string_lossy());
            let source = std::fs::read_to_string(&file).unwrap();
            if !declares_serde_struct(&source) {
                continue;
            }
            let lines: Vec<&str> = source.lines().collect();
            assert!(
                lines.windows(2).any(|pair| pair == [ATTR, FIELD]),
                "{name}: missing the extra field under its serde attribute"
            );
            counted.push(name);
        }
    }

    assert_eq!(counted.len(), 116, "serde model files: {counted:?}");
}

#[test]
fn series_keeps_unknown_fields_and_drops_explicit_nulls() {
    let series: models::SeriesResource = serde_json::from_value(json!({
        "id": 7,
        "title": "Show",
        "imdbId": null,
        "futureField": { "mode": "new" }
    }))
    .unwrap();

    assert_eq!(series.imdb_id, None);
    assert_eq!(
        series.extra.get("futureField"),
        Some(&json!({ "mode": "new" }))
    );
    assert_eq!(
        serde_json::to_value(&series).unwrap(),
        json!({ "id": 7, "title": "Show", "futureField": { "mode": "new" } })
    );
}

#[test]
fn provider_debug_masks_credentials_in_unknown_fields_and_secret_fields() {
    let indexer: models::IndexerResource = serde_json::from_value(json!({
        "id": 1,
        "apiKey": "SECRET",
        "nested": { "password": "SECRET" },
        "fields": [{ "name": "apiKey", "privacy": "apiKey", "value": "SECRET" }]
    }))
    .unwrap();

    let debug = format!("{indexer:?}");
    assert!(!debug.contains("SECRET"), "{debug}");
    assert!(debug.contains("apiKey"), "{debug}");
}

#[test]
fn unknown_fields_debug_masks_credential_like_keys() {
    let tag: models::TagResource =
        serde_json::from_value(json!({ "id": 1, "token": "SECRET", "color": "blue" })).unwrap();

    let debug = format!("{:?}", tag.extra);
    assert!(!debug.contains("SECRET"), "{debug}");
    assert!(debug.contains("blue"), "{debug}");
    assert_eq!(tag.extra.len(), 2);
    assert!(!tag.extra.is_empty());
    assert_eq!(tag.extra.iter().count(), 2);
}
