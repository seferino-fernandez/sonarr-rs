//! Generic provider contracts, metadata endpoints, and lossless wire round trips.

use crate::common::{client_for, fixture, id, memory, only_request};
use serde_json::{Value, json};
use sonarr_core::client::providers::{
    DownloadClient, ImportList, Indexer, Metadata, Notification, ProviderKind,
};
use sonarr_core::testing::{Canned, Recorded, RecordedBody};
use sonarr_core::{Error, Method};

fn metadata() -> Value {
    fixture("v3", "metadata")
}

fn force_save_true() -> Vec<(String, String)> {
    vec![("forceSave".to_owned(), "true".to_owned())]
}

#[tokio::test]
async fn metadata_list() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/{kind}", 200, json!([metadata()]));
    let result = client_for(&memory)
        .providers::<Metadata>()
        .list()
        .await
        .unwrap();
    assert_eq!(serde_json::to_value(result).unwrap(), json!([metadata()]));
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::GET, "/api/v3/metadata")
    );
}

#[tokio::test]
async fn metadata_get_and_not_found() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/{kind}/{id}", 200, metadata());
    memory.respond_with(Method::GET, "/api/v3/{kind}/{id}", Canned::text(404, ""));
    let client = client_for(&memory);
    let result = client.providers::<Metadata>().get(id(5)).await.unwrap();
    assert_eq!(serde_json::to_value(result).unwrap(), metadata());
    assert!(matches!(client.providers::<Metadata>().get(id(99)).await,
        Err(Error::NotFound { kind: "Metadata", id, .. }) if id == "99"));
    let paths: Vec<_> = memory.requests().into_iter().map(|r| r.path).collect();
    assert_eq!(paths, ["/api/v3/metadata/5", "/api/v3/metadata/99"]);
}

#[tokio::test]
async fn metadata_schema() {
    let memory = memory();
    let mut template = metadata();
    template.as_object_mut().unwrap().remove("id");
    template["presets"] = json!([]);
    memory.respond(Method::GET, "/api/v3/{kind}/schema", 200, json!([template]));
    let result = client_for(&memory)
        .providers::<Metadata>()
        .schema()
        .await
        .unwrap();
    assert_eq!(serde_json::to_value(result).unwrap(), json!([template]));
    assert_eq!(only_request(&memory).path, "/api/v3/metadata/schema");
}

#[expect(
    clippy::unwrap_used,
    reason = "the in-memory server answers with the fixture, so the call succeeds"
)]
async fn create_metadata(force_save: sonarr_core::models::ForceSave) {
    let memory = memory();
    let mut body = metadata();
    body.as_object_mut().unwrap().remove("id");
    memory.respond(Method::POST, "/api/v3/{kind}", 201, metadata());
    let result = client_for(&memory)
        .providers::<Metadata>()
        .create(serde_json::from_value(metadata()).unwrap(), force_save)
        .await
        .unwrap();
    assert_eq!(serde_json::to_value(result).unwrap(), metadata());
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::POST, "/api/v3/metadata")
    );
    assert_eq!(request.body, RecordedBody::Json(body));
    let expected_query = if force_save.is_yes() {
        force_save_true()
    } else {
        Vec::new()
    };
    assert_eq!(request.query, expected_query);
}

#[tokio::test]
async fn metadata_create_clears_id_and_omits_force_save() {
    create_metadata(sonarr_core::models::ForceSave::No).await;
}

#[tokio::test]
async fn metadata_create_clears_id_and_sends_force_save() {
    create_metadata(sonarr_core::models::ForceSave::Yes).await;
}

#[tokio::test]
async fn metadata_update() {
    let memory = memory();
    memory.respond(Method::PUT, "/api/v3/{kind}/{id}", 200, metadata());
    let result = client_for(&memory)
        .providers::<Metadata>()
        .update(
            serde_json::from_value(metadata()).unwrap(),
            sonarr_core::models::ForceSave::Yes,
        )
        .await
        .unwrap();
    assert_eq!(serde_json::to_value(result).unwrap(), metadata());
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::PUT, "/api/v3/metadata/5")
    );
    assert_eq!(request.query, force_save_true());
    assert_eq!(request.body, RecordedBody::Json(metadata()));
}

#[tokio::test]
async fn metadata_delete() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/{kind}/{id}", Canned::text(200, ""));
    client_for(&memory)
        .providers::<Metadata>()
        .delete(id(5))
        .await
        .unwrap();
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/metadata/5");
    assert_eq!(request.body, RecordedBody::None);
}

#[tokio::test]
async fn metadata_test_posts_the_fetched_resource() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/{kind}/{id}", 200, metadata());
    memory.respond_with(Method::POST, "/api/v3/{kind}/test", Canned::text(200, ""));
    let result = client_for(&memory)
        .providers::<Metadata>()
        .test(id(5), sonarr_core::models::ForceTest::No)
        .await
        .unwrap();
    assert!(result.is_valid);
    assert_eq!(
        result.validation_failures,
        [] as [sonarr_core::client::providers::ProviderValidationFailure; 0]
    );
    let requests = memory.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].path, "/api/v3/metadata/5");
    assert_eq!(requests[1].path, "/api/v3/metadata/test");
    assert_eq!(requests[1].query, Vec::new());
    assert_eq!(requests[1].body, RecordedBody::Json(metadata()));
}

#[expect(
    clippy::unwrap_used,
    reason = "the in-memory server answers every request the helper sends"
)]
#[expect(
    clippy::indexing_slicing,
    reason = "the fixture holds two results, so indexing either inserts rather than panics"
)]
async fn test_all_metadata(status: u16) {
    let memory = memory();
    let mut answer = fixture("v3", "provider_test_all_mixed");
    answer[0]["id"] = 5.into();
    answer[0]["isValid"] = json!(status == 200);
    answer[1]["id"] = 6.into();
    memory.respond(Method::POST, "/api/v3/{kind}/testall", status, answer);
    memory.respond(
        Method::GET,
        "/api/v3/{kind}",
        200,
        json!([metadata(), {"id": 6, "name": "List name", "implementation": "RoksboxMetadata"}]),
    );
    let results = client_for(&memory)
        .providers::<Metadata>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results.first().unwrap().name, "Kodi");
    assert_eq!(results.first().unwrap().is_valid, status == 200);
    assert_eq!(results.last().unwrap().name, "List name");
    let [testall, list] = <[Recorded; 2]>::try_from(memory.requests()).unwrap();
    assert_eq!(
        (testall.method, testall.path.as_str()),
        (Method::POST, "/api/v3/metadata/testall")
    );
    assert_eq!(testall.body, RecordedBody::None);
    assert_eq!(
        (list.method, list.path.as_str()),
        (Method::GET, "/api/v3/metadata")
    );
}

#[tokio::test]
async fn metadata_testall_backfills_blank_names() {
    test_all_metadata(200).await;
}

#[tokio::test]
async fn metadata_testall_accepts_400_results_and_backfills_names() {
    test_all_metadata(400).await;
}

#[expect(
    clippy::unwrap_used,
    reason = "the in-memory server answers every request the helper sends"
)]
async fn round_trip<K: ProviderKind>(implementation: &str, field: Value) {
    let memory = memory();
    let body = json!({
        "id": 5, "name": implementation, "implementation": implementation,
        "configContract": format!("{implementation}Settings"), "tags": [],
        "futureSetting": {"enabled": true},
        "fields": [field]
    });
    memory.respond(Method::GET, "/api/v3/{kind}/{id}", 200, body.clone());
    memory.respond(Method::PUT, "/api/v3/{kind}/{id}", 200, body.clone());
    let client = client_for(&memory);
    let resource = client.providers::<K>().get(id(5)).await.unwrap();
    let updated = client
        .providers::<K>()
        .update(resource, sonarr_core::models::ForceSave::No)
        .await
        .unwrap();
    assert_eq!(serde_json::to_value(updated).unwrap(), body);
    let endpoint = format!("/api/v3/{}/5", K::PATH);
    let [get, put] = <[Recorded; 2]>::try_from(memory.requests()).unwrap();
    assert_eq!(
        (get.method, get.path.as_str()),
        (Method::GET, endpoint.as_str())
    );
    assert_eq!(
        (put.method, put.path.as_str()),
        (Method::PUT, endpoint.as_str())
    );
    assert_eq!(put.query, Vec::new());
    assert_eq!(put.body, RecordedBody::Json(body));
}

#[tokio::test]
async fn indexer_round_trip_preserves_unknown_keys() {
    round_trip::<Indexer>("Newznab", json!({"name": "baseUrl", "value": "https://indexer.example.test", "privacy": "normal", "futureFieldSetting": 7})).await;
}

#[tokio::test]
async fn download_client_round_trip_preserves_unknown_keys() {
    round_trip::<DownloadClient>(
        "QBittorrent",
        json!({"name": "host", "value": "localhost", "privacy": "normal", "futureFieldSetting": 7}),
    )
    .await;
}

#[tokio::test]
async fn notification_round_trip_preserves_unknown_keys() {
    round_trip::<Notification>("Webhook", json!({"name": "url", "value": "https://notify.example.test", "privacy": "normal", "futureFieldSetting": 7})).await;
}

#[tokio::test]
async fn import_list_round_trip_preserves_unknown_keys() {
    round_trip::<ImportList>("SonarrImport", json!({"name": "baseUrl", "value": "https://sonarr.example.test", "privacy": "normal", "futureFieldSetting": 7})).await;
}

#[tokio::test]
async fn metadata_round_trip_preserves_unknown_keys() {
    round_trip::<Metadata>("XbmcMetadata", json!({"name": "seriesMetadata", "value": true, "privacy": "normal", "futureFieldSetting": 7})).await;
}

#[tokio::test]
async fn metadata_refuses_masked_secret_with_changed_implementation() {
    let memory = memory();
    let mut stored = metadata();
    stored["fields"].as_array_mut().unwrap().push(json!({
        "name": "apiKey", "value": "********", "privacy": "apiKey"
    }));
    memory.respond(Method::GET, "/api/v3/{kind}/{id}", 200, stored.clone());
    let mut outgoing = stored;
    outgoing["implementation"] = "RoksboxMetadata".into();
    let error = client_for(&memory)
        .providers::<Metadata>()
        .update(
            serde_json::from_value(outgoing).unwrap(),
            sonarr_core::models::ForceSave::No,
        )
        .await
        .unwrap_err();
    assert!(matches!(error, Error::InvalidInput { message, field }
        if field == "apiKey, implementation" && message ==
        "masked secret kept from the server would be sent with changed provider settings: apiKey (implementation); send the real secret value to use it with the changed settings"));
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::GET, "/api/v3/metadata/5")
    );
}
