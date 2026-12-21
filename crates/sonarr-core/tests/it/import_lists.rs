//! Import lists and import list exclusions on
//! [`SonarrClient`](sonarr_core::SonarrClient).

use crate::common::{client_for, fixture, id, ids, memory, only_request};
use serde_json::json;
use sonarr_core::client::providers::ImportList;
use sonarr_core::models::ImportListExclusionResource;
use sonarr_core::requests::Paging;
use sonarr_core::testing::{Canned, InMemory, RecordedBody};
use sonarr_core::{Error, Method};

/// A configured Trakt user list, as `GET /importlist/{id}` returns it, with an
/// `apiKey`-privacy field and a `futureSetting` key the typed model omits.
fn trakt_list() -> serde_json::Value {
    let mut list = fixture("v3", "import_list_trakt");
    if let Some(object) = list.as_object_mut() {
        object.insert("futureSetting".to_owned(), json!(7));
    }
    list
}

fn exclusion() -> serde_json::Value {
    fixture("v3", "import_list_exclusion")
}

#[tokio::test]
async fn import_lists_parses_configured_lists() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/{kind}",
        200,
        json!([
            trakt_list(),
            {"id": 4, "name": "Plex Watchlist", "implementation": "PlexImport", "fields": []}
        ]),
    );

    let lists = client_for(&memory)
        .providers::<ImportList>()
        .list()
        .await
        .unwrap();
    assert_eq!(lists.len(), 2);
    assert_eq!(lists[0].id, Some(id(3)));
    assert_eq!(lists[0].name, Some("Trakt Watchlist".to_string()));
    assert_eq!(lists[0].implementation, Some("TraktUserImport".to_string()));
    // Core returns secrets raw; redaction happens at the display boundary.
    let fields = lists[0].fields.clone().unwrap();
    assert_eq!(fields[1].value, Some(json!("synthetic-token")));
    assert_eq!(lists[1].name, Some("Plex Watchlist".to_string()));
    assert_eq!(only_request(&memory).path, "/api/v3/importlist");
}

#[tokio::test]
async fn import_list_get_fetches_one_list() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/{kind}/{id}", 200, trakt_list());

    let list = client_for(&memory)
        .providers::<ImportList>()
        .get(id(3))
        .await
        .unwrap();
    assert_eq!(list.id, Some(id(3)));
    assert_eq!(list.root_folder_path, Some("/tv".to_string()));
    assert_eq!(only_request(&memory).path, "/api/v3/importlist/3");
}

#[tokio::test]
async fn import_list_schema_parses_templates() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/{kind}/schema",
        200,
        fixture("v3", "import_list_schema"),
    );

    let templates = client_for(&memory)
        .providers::<ImportList>()
        .schema()
        .await
        .unwrap();
    assert_eq!(templates.len(), 2);
    assert_eq!(
        templates[0].implementation,
        Some("TraktUserImport".to_string())
    );
    assert_eq!(
        templates[1].config_contract,
        Some("PlexListSettings".to_string())
    );
    assert_eq!(only_request(&memory).path, "/api/v3/importlist/schema");
}

#[tokio::test]
async fn import_list_test_valid_on_200_reposts_fetched_list() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/{kind}/{id}", 200, trakt_list());
    memory.respond_with(Method::POST, "/api/v3/{kind}/test", Canned::text(200, ""));

    let result = client_for(&memory)
        .providers::<ImportList>()
        .test(id(3), sonarr_core::models::ForceTest::No)
        .await
        .unwrap();
    assert!(result.is_valid);
    assert_eq!(
        result.validation_failures,
        [] as [sonarr_core::client::providers::ProviderValidationFailure; 0]
    );
    let requests = memory.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].path, "/api/v3/importlist/3");
    assert_eq!(
        (requests[1].method.clone(), requests[1].path.as_str()),
        (Method::POST, "/api/v3/importlist/test")
    );
    // The fetched list is POSTed back unchanged, unknown keys included.
    assert_eq!(requests[1].body, RecordedBody::Json(trakt_list()));
}

#[tokio::test]
async fn import_list_test_400_surfaces_validation_failures() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/{kind}/{id}", 200, trakt_list());
    memory.respond(
        Method::POST,
        "/api/v3/{kind}/test",
        400,
        json!([
            {"propertyName": "accessToken", "errorMessage": "Access token expired",
             "severity": "error"},
            {"propertyName": "limit", "errorMessage": "Limit is high",
             "severity": "warning", "isWarning": true}
        ]),
    );

    let result = client_for(&memory)
        .providers::<ImportList>()
        .test(id(3), sonarr_core::models::ForceTest::No)
        .await
        .unwrap();
    assert!(!result.is_valid);
    assert_eq!(result.validation_failures.len(), 2);
    let first = &result.validation_failures[0];
    assert_eq!(first.property_name, "accessToken");
    assert_eq!(first.error_message, "Access token expired");
    assert_eq!(first.severity, "error");
    assert!(!first.is_warning);
    let second = &result.validation_failures[1];
    assert_eq!(second.severity, "warning");
    assert!(second.is_warning);
    assert_eq!(memory.requests()[1].path, "/api/v3/importlist/test");
}

/// Queues `POST /importlist/testall` answering `status` with a mixed sweep
/// whose entries omit `name`, plus the import-list list names come from.
#[expect(
    clippy::indexing_slicing,
    reason = "both fixtures hold two results, the second with one failure"
)]
fn queue_test_all(memory: &InMemory, status: u16) {
    let mut results = fixture("v3", "provider_test_all_mixed");
    let mut lists = fixture("v3", "provider_list_good_bad");
    for (index, (id, name)) in [(3, "Trakt Watchlist"), (4, "Plex Watchlist")]
        .into_iter()
        .enumerate()
    {
        results[index]["id"] = json!(id);
        lists[index]["id"] = json!(id);
        lists[index]["name"] = json!(name);
    }
    let failure = &mut results[1]["validationFailures"][0];
    failure["propertyName"] = "accessToken".into();
    failure["errorMessage"] = "Unauthorized".into();
    memory.respond(Method::POST, "/api/v3/{kind}/testall", status, results);
    memory.respond(Method::GET, "/api/v3/{kind}", 200, lists);
}

#[expect(
    clippy::indexing_slicing,
    reason = "a panicking index is the assertion in this test helper"
)]
fn assert_testall_results(
    memory: &InMemory,
    results: &[sonarr_core::client::providers::ProviderTestAllResult<
        sonarr_core::models::ImportListId,
    >],
) {
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].id, id(3));
    assert_eq!(results[0].name, "Trakt Watchlist");
    assert!(results[0].is_valid);
    assert_eq!(
        results[0].validation_failures,
        [] as [sonarr_core::client::providers::ProviderValidationFailure; 0]
    );
    assert_eq!(results[1].id, id(4));
    assert_eq!(results[1].name, "Plex Watchlist");
    assert!(!results[1].is_valid);
    let failure = &results[1].validation_failures[0];
    assert_eq!(failure.property_name, "accessToken");
    assert_eq!(failure.error_message, "Unauthorized");
    assert_eq!(failure.severity, "error");
    assert!(!failure.is_warning);
    let paths: Vec<_> = memory.requests().into_iter().map(|r| r.path).collect();
    assert_eq!(paths, ["/api/v3/importlist/testall", "/api/v3/importlist"]);
}

#[tokio::test]
async fn import_list_testall_200_parses_results_and_backfills_names() {
    let memory = memory();
    queue_test_all(&memory, 200);
    let results = client_for(&memory)
        .providers::<ImportList>()
        .test_all()
        .await
        .unwrap();
    assert_testall_results(&memory, &results);
}

#[tokio::test]
async fn import_list_testall_400_with_results_returns_ok_with_names() {
    let memory = memory();
    queue_test_all(&memory, 400);
    let results = client_for(&memory)
        .providers::<ImportList>()
        .test_all()
        .await
        .unwrap();
    assert_testall_results(&memory, &results);
}

#[tokio::test]
async fn import_list_delete_succeeds() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/{kind}/{id}", Canned::text(200, ""));

    client_for(&memory)
        .providers::<ImportList>()
        .delete(id(3))
        .await
        .unwrap();
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::DELETE, "/api/v3/importlist/3")
    );
}

#[tokio::test]
async fn import_list_delete_404_maps_to_api_error() {
    let memory = memory();
    memory.respond_with(
        Method::DELETE,
        "/api/v3/{kind}/{id}",
        Canned::text(404, "Not Found"),
    );

    let error = client_for(&memory)
        .providers::<ImportList>()
        .delete(id(99))
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::NotFound { kind: "Import list", ref id } if id == "99"),
        "expected NotFound, got {error:?}"
    );
    assert_eq!(only_request(&memory).path, "/api/v3/importlist/99");
}

#[tokio::test]
async fn exclusions_sends_paging_to_paged_endpoint_and_parses_records() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/importlistexclusion/paged",
        200,
        fixture("v3", "import_list_exclusion_page"),
    );

    let page = client_for(&memory)
        .import_list_exclusions()
        .paged(Paging {
            page: Some(2),
            page_size: Some(500),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(page.page, Some(2));
    assert_eq!(page.total_records, Some(502));
    let records = page.records.unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].id, Some(id(11)));
    assert_eq!(records[0].tvdb_id, Some(81189));
    assert_eq!(records[1].title, Some("Game of Thrones".to_string()));
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/importlistexclusion/paged");
    assert_eq!(
        request.query,
        [("page", "2"), ("pageSize", "500")].map(|(k, v)| (k.to_owned(), v.to_owned()))
    );
}

#[tokio::test]
async fn exclusion_get_fetches_one() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/importlistexclusion/{id}",
        200,
        exclusion(),
    );

    let exclusion = client_for(&memory)
        .import_list_exclusions()
        .get(id(11))
        .await
        .unwrap();
    assert_eq!(exclusion.tvdb_id, Some(81189));
    assert_eq!(only_request(&memory).path, "/api/v3/importlistexclusion/11");
}

#[tokio::test]
async fn exclusion_create_returns_assigned_id() {
    let memory = memory();
    let mut created_body = exclusion();
    created_body["id"] = 13.into();
    memory.respond(
        Method::POST,
        "/api/v3/importlistexclusion",
        201,
        created_body,
    );

    let created = client_for(&memory)
        .import_list_exclusions()
        .create(ImportListExclusionResource {
            tvdb_id: Some(81189),
            title: Some("Breaking Bad".to_string()),
            ..ImportListExclusionResource::default()
        })
        .await
        .unwrap();
    assert_eq!(created.id, Some(id(13)));
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::POST, "/api/v3/importlistexclusion")
    );
    assert_eq!(
        request.body,
        RecordedBody::Json(json!({"tvdbId": 81189, "title": "Breaking Bad"}))
    );
}

#[tokio::test]
async fn exclusion_update_round_trips_the_body() {
    let memory = memory();
    let mut body = exclusion();
    body["title"] = "Breaking Bad (2008)".into();
    memory.respond(
        Method::PUT,
        "/api/v3/importlistexclusion/{id}",
        202,
        body.clone(),
    );

    let exclusion: ImportListExclusionResource = serde_json::from_value(body.clone()).unwrap();
    let updated = client_for(&memory)
        .import_list_exclusions()
        .update(exclusion.clone())
        .await
        .unwrap();
    assert_eq!(updated, exclusion);
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::PUT, "/api/v3/importlistexclusion/11")
    );
    assert_eq!(request.body, RecordedBody::Json(body));
}

#[tokio::test]
async fn exclusion_update_without_id_sends_no_request() {
    let memory = memory();

    let error = client_for(&memory)
        .import_list_exclusions()
        .update(ImportListExclusionResource {
            tvdb_id: Some(81189),
            ..ImportListExclusionResource::default()
        })
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::InvalidInput { .. }),
        "expected InvalidInput, got {error:?}"
    );
    assert_eq!(memory.requests(), Vec::new());
}

#[tokio::test]
async fn exclusion_delete_succeeds() {
    let memory = memory();
    memory.respond_with(
        Method::DELETE,
        "/api/v3/importlistexclusion/{id}",
        Canned::text(200, ""),
    );

    client_for(&memory)
        .import_list_exclusions()
        .delete(id(11))
        .await
        .unwrap();
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::DELETE, "/api/v3/importlistexclusion/11")
    );
}

#[tokio::test]
async fn exclusion_bulk_delete_sends_ids_to_bulk_endpoint() {
    let memory = memory();
    memory.respond_with(
        Method::DELETE,
        "/api/v3/importlistexclusion/bulk",
        Canned::text(200, ""),
    );

    client_for(&memory)
        .import_list_exclusions()
        .bulk_delete(ids([11, 12]))
        .await
        .unwrap();
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::DELETE, "/api/v3/importlistexclusion/bulk")
    );
    assert_eq!(request.body, RecordedBody::Json(json!({"ids": [11, 12]})));
}
