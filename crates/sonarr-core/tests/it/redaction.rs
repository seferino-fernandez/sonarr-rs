//! Redaction of presented output through `Redacted`.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sonarr_core::redact::{REDACTION_MASK, Redacted, Secrets, redact_text};
use sonarr_core::{Config, SecretString, SonarrClient, models};

const CONFIGURED_KEY: &str = "c0nf1gur3dk3y0123456789abcdef0001";

#[expect(
    clippy::unwrap_used,
    reason = "the base URL and API key literals are valid"
)]
fn client() -> SonarrClient {
    let config = Config::new(
        "http://localhost:8989".parse().unwrap(),
        SecretString::from(CONFIGURED_KEY.to_owned()),
    );
    SonarrClient::from_config(&config).unwrap()
}

/// Asserts that no sentinel in `sentinels` survives in any presentation of
/// `value`.
#[expect(
    clippy::unwrap_used,
    reason = "every value the tests redact serializes to JSON"
)]
fn assert_hidden<T: serde::Serialize>(value: &T, secrets: &Secrets, sentinels: &[&str]) {
    let redacted = Redacted::new(value, secrets).unwrap();
    let text = redacted.to_text();
    let json = redacted.to_json_value().to_string();
    let debug = format!("{redacted:?}");
    let (parts_value, parts_text) = Redacted::new(value, secrets).unwrap().into_parts();
    for sentinel in sentinels {
        for (face, shown) in [
            ("to_text", &text),
            ("to_json_value", &json),
            ("Debug", &debug),
            ("into_parts value", &parts_value.to_string()),
            ("into_parts text", &parts_text),
        ] {
            assert!(
                !shown.contains(sentinel),
                "{sentinel} leaked by {face}: {shown}"
            );
        }
    }
    assert!(text.contains(REDACTION_MASK), "nothing masked: {text}");
}

fn provider_fields(privacy: &str, name: &str, sentinel: &str) -> Value {
    json!([
        {"name": name, "value": sentinel, "privacy": privacy},
        {"name": "host", "value": "localhost", "privacy": "normal"}
    ])
}

/// `value`'s own `Debug`, for a model decoded from `json`.
#[expect(clippy::unwrap_used, reason = "every literal decodes as its model")]
fn debug_of<T: serde::de::DeserializeOwned + std::fmt::Debug>(json: Value) -> String {
    format!("{:?}", serde_json::from_value::<T>(json).unwrap())
}

#[expect(
    clippy::expect_used,
    reason = "the iterator always contains three timing runs"
)]
#[expect(
    clippy::unwrap_used,
    reason = "redacting the generated JSON values succeeds"
)]
fn fastest_redaction(value: &Value, secrets: &Secrets) -> Duration {
    (0..3)
        .map(|_| {
            let started = Instant::now();
            let redacted = Redacted::new(value, secrets).unwrap();
            let _text = redacted.to_text();
            started.elapsed()
        })
        .min()
        .expect("three timing runs are present")
}

#[test]
fn models_that_carry_credentials_mask_them_in_their_own_debug() {
    let provider =
        json!({"name": "P", "fields": provider_fields("apiKey", "apiKey", "sentinel-debug")});
    let field = json!({"name": "apiKey", "value": "sentinel-debug", "privacy": "apiKey"});
    let host = json!({"apiKey": "sentinel-debug", "username": "operator"});
    for (type_name, debug) in [
        (
            "IndexerResource",
            debug_of::<models::IndexerResource>(provider.clone()),
        ),
        (
            "DownloadClientResource",
            debug_of::<models::DownloadClientResource>(provider.clone()),
        ),
        (
            "ImportListResource",
            debug_of::<models::ImportListResource>(provider.clone()),
        ),
        (
            "NotificationResource",
            debug_of::<models::NotificationResource>(provider.clone()),
        ),
        (
            "MetadataResource",
            debug_of::<models::MetadataResource>(provider),
        ),
        ("Field", debug_of::<models::Field>(field)),
        (
            "HostConfigResource",
            debug_of::<models::HostConfigResource>(host),
        ),
    ] {
        assert!(debug.starts_with(type_name), "{debug}");
        assert!(debug.contains(REDACTION_MASK), "{debug}");
        assert!(!debug.contains("sentinel-debug"), "{debug}");
    }
}

#[test]
fn sentinels_never_reach_any_face_of_redacted_output() {
    let client = client();
    let secrets = client.secrets();

    let indexer: models::IndexerResource = serde_json::from_value(json!({
        "name": "Indexer", "implementation": "Newznab",
        "fields": provider_fields("apiKey", "apiKey", "sentinel-indexer-1")
    }))
    .unwrap();
    assert_hidden(&indexer, secrets, &["sentinel-indexer-1"]);
    assert_hidden(&indexer.fields, secrets, &["sentinel-indexer-1"]);

    let download: models::DownloadClientResource = serde_json::from_value(json!({
        "name": "Client", "fields": provider_fields("password", "password", "sentinel-download-2")
    }))
    .unwrap();
    assert_hidden(&download, secrets, &["sentinel-download-2"]);

    let import_list: models::ImportListResource = serde_json::from_value(json!({
        "name": "List", "fields": provider_fields("normal", "accessToken", "sentinel-list-3")
    }))
    .unwrap();
    assert_hidden(&import_list, secrets, &["sentinel-list-3"]);

    let notification: models::NotificationResource = serde_json::from_value(json!({
        "name": "Note", "fields": provider_fields("userName", "username", "sentinel-note-4")
    }))
    .unwrap();
    assert_hidden(&notification, secrets, &["sentinel-note-4"]);

    let metadata: models::MetadataResource = serde_json::from_value(json!({
        "name": "Meta", "fields": provider_fields("apiKey", "token", "sentinel-meta-5")
    }))
    .unwrap();
    assert_hidden(&metadata, secrets, &["sentinel-meta-5"]);

    let host: models::HostConfigResource = serde_json::from_value(json!({
        "apiKey": "sentinel-host-6", "password": "sentinel-host-7",
        "passwordConfirmation": "sentinel-host-7", "proxyPassword": "sentinel-host-8",
        "sslCertPassword": "sentinel-host-9", "oidcClientSecret": "sentinel-host-10",
        "username": "operator"
    }))
    .unwrap();
    assert_hidden(
        &host,
        secrets,
        &[
            "sentinel-host-6",
            "sentinel-host-7",
            "sentinel-host-8",
            "sentinel-host-9",
            "sentinel-host-10",
        ],
    );
    assert!(format!("{host:?}").contains("operator"));
    assert!(!format!("{host:?}").contains("sentinel-host"));

    let tag: models::TagResource = serde_json::from_value(json!({
        "id": 1, "label": "tv",
        "apiKey": "sentinel-extra-11",
        "Settings": {"X_Api_Key": "sentinel-extra-12"}
    }))
    .unwrap();
    assert_hidden(&tag, secrets, &["sentinel-extra-11", "sentinel-extra-12"]);
    assert!(!format!("{:?}", tag.extra).contains("sentinel-extra"));

    for text in [
        "https://indexer.example/api?t=search&apikey=sentinel-query-13&limit=5",
        "https://indexer.example/api?api%5Fkey=sentinel-query-14",
        "https://indexer.example/api/0a1b2c3d4e5f60718293a4b5c6d7e8f9/series",
        "https://tracker.example/rss/sentinel0passkey0000015",
        "https://tracker.example/passkey/sentinel-path-16/announce",
        "Authorization: Bearer sentinel-bearer-17",
        "Cookie: session=sentinel-cookie-18",
        "X-Api-Key: sentinel-header-19",
        "https://user:sentinel-userinfo-20@proxy.example:8080/",
    ] {
        let sentinel = text
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .find(|word| word.starts_with("sentinel") || word.starts_with("0a1b2c"))
            .unwrap();
        assert_hidden(&json!({"note": text}), secrets, &[sentinel]);
        assert!(!redact_text(text).contains(sentinel), "{text}");
    }

    let free_text = format!("upstream echoed {CONFIGURED_KEY} back");
    assert_hidden(&json!({"message": free_text}), secrets, &[CONFIGURED_KEY]);
    assert!(!secrets.redact_text(&free_text).contains(CONFIGURED_KEY));
}

#[test]
fn masked_scalars_keep_their_key_and_siblings_stay_byte_identical() {
    let value = json!({
        "port": 8989,
        "token": 123_456,
        "apiKey": true,
        "sessionSecret": null,
        "name": "Sonarr \"main\"",
        "ratio": 1.25,
        "tags": [1, 2, 3]
    });
    let redacted = Redacted::new(&value, &Secrets::default()).unwrap();
    let masked = redacted.to_json_value();
    assert_eq!(masked["token"], json!(REDACTION_MASK));
    assert_eq!(masked["apiKey"], json!(REDACTION_MASK));
    assert_eq!(masked["sessionSecret"], Value::Null);
    for sibling in ["port", "name", "ratio", "tags"] {
        assert_eq!(
            masked[sibling].to_string(),
            value[sibling].to_string(),
            "{sibling} changed"
        );
    }
    assert_eq!(redacted.as_redacted_ref(), &masked);
    assert_eq!(redacted.to_text(), serde_json::to_string(&masked).unwrap());
}

#[test]
fn redacting_a_mebibyte_of_json_is_linear() {
    fn generated_value(target_bytes: usize) -> Value {
        let mut object = serde_json::Map::new();
        let mut index = 0_u32;
        let mut serialized_bytes = 2;
        while object.len() < 50_000 && serialized_bytes < target_bytes {
            let key = match index % 4 {
                0 => format!("apiKey{index}"),
                1 => format!("note{index}"),
                2 => format!("url{index}"),
                _ => format!("count{index}"),
            };
            let value = match index % 4 {
                0 => json!("secret-value"),
                1 => json!("Authorization: Bearer abc password=x"),
                2 => json!("https://u:p@host.example/rss/0123456789abcdef0123?token=t"),
                _ => json!(index),
            };
            serialized_bytes += key.len() + value.to_string().len() + 4;
            object.insert(key, value);
            index += 1;
        }
        Value::Object(object)
    }

    let small = generated_value(64 * 1024);
    let large = generated_value(1 << 20);
    let small_bytes = small.to_string().len();
    let large_bytes = large.to_string().len();
    assert!(large_bytes >= 1 << 20);
    assert!(small_bytes >= 64 * 1024);
    let secrets = client();

    let small_time = fastest_redaction(&small, secrets.secrets());
    let large_time = fastest_redaction(&large, secrets.secrets());
    let ratio = large_time.as_secs_f64() / small_time.as_secs_f64();
    assert!(
        large_time <= small_time * 64,
        "large redaction took {large_time:?}, small redaction took {small_time:?} (ratio {ratio:.2}x)"
    );
}
