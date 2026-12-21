//! Auto-tagging CRUD and schema on [`SonarrClient`](sonarr_core::SonarrClient).

use crate::common::{client_for, fixture, id, ids, memory, only_request};
use serde_json::json;
use sonarr_core::testing::{Canned, RecordedBody};
use sonarr_core::{Error, Method, models};

fn auto_tagging_json(id: i32, name: &str) -> serde_json::Value {
    let mut body = fixture("v3", "auto_tagging");
    if let Some(object) = body.as_object_mut() {
        object.insert("id".to_owned(), json!(id));
        object.insert("name".to_owned(), json!(name));
    }
    body
}

fn spec_json() -> serde_json::Value {
    fixture("v3", "auto_tagging")
        .pointer("/specifications/0")
        .cloned()
        .unwrap_or_default()
}

#[tokio::test]
async fn list_parses_the_array() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/autotagging",
        200,
        json!([auto_tagging_json(1, "anime"), auto_tagging_json(2, "kids")]),
    );

    let rules = client_for(&memory).auto_tagging().list().await.unwrap();
    let ids: Vec<_> = rules.iter().map(|rule| rule.id).collect();
    assert_eq!(ids, vec![Some(id(1)), Some(id(2))]);
    assert_eq!(only_request(&memory).path, "/api/v3/autotagging");
}

#[tokio::test]
async fn get_fetches_by_id() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/autotagging/{id}",
        200,
        auto_tagging_json(4, "anime"),
    );

    let rule = client_for(&memory).auto_tagging().get(id(4)).await.unwrap();
    assert_eq!(rule.id, Some(id(4)));
    assert_eq!(rule.name, Some("anime".to_string()));
    assert_eq!(rule.tags, Some(ids([3])));
    assert_eq!(only_request(&memory).path, "/api/v3/autotagging/4");
}

#[tokio::test]
async fn create_sends_no_id_and_parses_the_201() {
    let mut body = auto_tagging_json(0, "anime");
    body.as_object_mut().unwrap().remove("id");
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/autotagging",
        201,
        auto_tagging_json(7, "anime"),
    );

    let resource: models::AutoTaggingResource = serde_json::from_value(body.clone()).unwrap();
    let created = client_for(&memory)
        .auto_tagging()
        .create(resource)
        .await
        .unwrap();
    assert_eq!(created.id, Some(id(7)));
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::POST, "/api/v3/autotagging")
    );
    assert_eq!(request.body, RecordedBody::Json(body));
}

#[tokio::test]
async fn update_takes_its_path_id_from_the_body_and_parses_the_202() {
    let body = auto_tagging_json(5, "renamed");
    let memory = memory();
    memory.respond(Method::PUT, "/api/v3/autotagging/{id}", 202, body.clone());

    let resource: models::AutoTaggingResource = serde_json::from_value(body.clone()).unwrap();
    let updated = client_for(&memory)
        .auto_tagging()
        .update(resource)
        .await
        .unwrap();
    assert_eq!(updated.id, Some(id(5)));
    assert_eq!(updated.name, Some("renamed".to_string()));
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::PUT, "/api/v3/autotagging/5")
    );
    assert_eq!(request.body, RecordedBody::Json(body));
}

#[tokio::test]
async fn update_without_an_id_fails_before_any_request() {
    let memory = memory();

    let error = client_for(&memory)
        .auto_tagging()
        .update(models::AutoTaggingResource::default())
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::InvalidInput { .. }),
        "expected Error::InvalidInput, got {error:?}"
    );
    assert_eq!(memory.requests(), Vec::new());
}

#[tokio::test]
async fn update_round_trips_an_unknown_top_level_field_from_get() {
    let mut stored = auto_tagging_json(6, "anime");
    stored
        .as_object_mut()
        .unwrap()
        .insert("futureSetting".to_string(), json!({"keep": 1}));
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/autotagging/{id}", 200, stored.clone());
    memory.respond(Method::PUT, "/api/v3/autotagging/{id}", 202, stored.clone());

    let client = client_for(&memory);
    let rule = client.auto_tagging().get(id(6)).await.unwrap();
    client.auto_tagging().update(rule).await.unwrap();
    let requests = memory.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        (requests[1].method.clone(), requests[1].path.as_str()),
        (Method::PUT, "/api/v3/autotagging/6")
    );
    assert_eq!(requests[1].body, RecordedBody::Json(stored));
}

#[tokio::test]
async fn schema_keeps_every_key_the_server_sends() {
    let mut template = spec_json();
    let object = template.as_object_mut().unwrap();
    object.insert("implementationName".to_string(), json!("Series Type"));
    object.insert("infoLink".to_string(), json!("https://wiki"));
    object.insert(
        "fields".to_string(),
        json!([{
            "order": 0,
            "name": "value",
            "label": "Series Type",
            "value": 0,
            "type": "select",
            "futureFieldKey": ["kept"]
        }]),
    );
    let body = json!([template]);
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/autotagging/schema", 200, body.clone());

    let schema = client_for(&memory).auto_tagging().schema().await.unwrap();
    assert_eq!(serde_json::to_value(&schema).unwrap(), body);
    assert_eq!(only_request(&memory).path, "/api/v3/autotagging/schema");
}

#[tokio::test]
async fn delete_sends_delete_by_id() {
    let memory = memory();
    memory.respond_with(
        Method::DELETE,
        "/api/v3/autotagging/{id}",
        Canned::text(200, ""),
    );

    client_for(&memory)
        .auto_tagging()
        .delete(id(8))
        .await
        .unwrap();
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::DELETE, "/api/v3/autotagging/8")
    );
}

#[tokio::test]
async fn validation_rejection_surfaces_as_api_error() {
    let memory = memory();
    memory.respond_with(
        Method::POST,
        "/api/v3/autotagging",
        Canned::text(400, "Name must be unique"),
    );

    let error = client_for(&memory)
        .auto_tagging()
        .create(models::AutoTaggingResource::default())
        .await
        .unwrap_err();
    let Error::Api(api) = error else {
        panic!("expected Error::Api, got {error:?}");
    };
    let (status, message) = (api.status(), api.message().to_owned());
    assert_eq!(status, 400);
    assert!(message.contains("Name must be unique"), "{message}");
}
