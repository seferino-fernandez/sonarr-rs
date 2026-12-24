//! `Debug` output, which can reach a log, leaves out values that can be
//! credentials, while the data itself stays as Sonarr sent it.

use serde_json::{Value, json};
use sonarr_core::{Config, SecretString, SonarrClient, models};

const SENTINEL: &str = "sentinel-credential";

/// Decodes `json` as `T`, expects its serialized form to equal `json`, and
/// returns its `Debug` output.
#[expect(clippy::unwrap_used, reason = "every literal decodes as its model")]
fn debug_of<T>(json: &Value) -> String
where
    T: serde::de::DeserializeOwned + serde::Serialize + std::fmt::Debug,
{
    let model: T = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(&serde_json::to_value(&model).unwrap(), json);
    format!("{model:?}")
}

#[test]
fn models_leave_credentials_out_of_debug_but_not_out_of_their_data() {
    let field = json!({"name": "apiKey", "value": SENTINEL, "privacy": "apiKey"});
    let headers = json!({"name": "headers", "value": [{"key": "X-Any", "value": SENTINEL}]});
    let provider = json!({"name": "P", "fields": [field, headers], "futureKey": SENTINEL});
    let url = format!("https://indexer.example/api?apikey={SENTINEL}");
    for (type_name, debug) in [
        (
            "IndexerResource",
            debug_of::<models::IndexerResource>(&provider),
        ),
        (
            "DownloadClientResource",
            debug_of::<models::DownloadClientResource>(&provider),
        ),
        (
            "ImportListResource",
            debug_of::<models::ImportListResource>(&provider),
        ),
        (
            "NotificationResource",
            debug_of::<models::NotificationResource>(&provider),
        ),
        (
            "MetadataResource",
            debug_of::<models::MetadataResource>(&provider),
        ),
        ("Field", debug_of::<models::Field>(&field)),
        (
            "HostConfigResource",
            debug_of::<models::HostConfigResource>(
                &json!({"apiKey": SENTINEL, "password": SENTINEL, "proxyPassword": SENTINEL}),
            ),
        ),
        (
            "HistoryResource",
            debug_of::<models::HistoryResource>(&json!({"data": {"downloadUrl": url}})),
        ),
        (
            "ReleaseResource",
            debug_of::<models::ReleaseResource>(&json!({"guid": url, "downloadUrl": url})),
        ),
        (
            "TagResource",
            debug_of::<models::TagResource>(&json!({"id": 1, "label": "tv", "token": SENTINEL})),
        ),
    ] {
        assert!(debug.starts_with(type_name), "{debug}");
        assert!(!debug.contains(SENTINEL), "{debug}");
    }
}

#[test]
fn debug_names_the_field_and_the_unknown_keys_it_leaves_out() {
    let debug = debug_of::<models::IndexerResource>(&json!({
        "fields": [{"name": "apiKey", "value": SENTINEL}],
        "futureKey": SENTINEL
    }));
    assert!(debug.contains("Field { name: Some(\"apiKey\")"), "{debug}");
    assert!(debug.contains("UnknownFields {\"futureKey\"}"), "{debug}");
}

#[test]
fn a_client_and_its_config_never_show_the_api_key() {
    let config = Config::new(
        "http://localhost:8989".parse().unwrap(),
        SecretString::from(SENTINEL),
    );
    let client = SonarrClient::from_config(&config).unwrap();
    let request = client
        .request(sonarr_core::Method::POST, ["api", "v3", "tag"])
        .query(&[("apikey", SENTINEL)])
        .json(&json!({"password": SENTINEL}));
    assert_eq!(
        format!("{request:?}"),
        r#"Request { method: POST, segments: ["api", "v3", "tag"], .. }"#
    );
    for debug in [
        format!("{config:?}"),
        format!("{client:?}"),
        format!("{request:?}"),
    ] {
        assert!(!debug.contains(SENTINEL), "{debug}");
    }
}
