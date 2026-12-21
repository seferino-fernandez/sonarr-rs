//! Integration tests for bulk-update response shapes.
//!
//! Custom formats use [`SonarrClient::request`] to preserve the request bodies
//! not exposed by its convenience wrapper. Providers use the matching
//! [`SonarrClient`] bulk-edit methods.
//!
//! [`SonarrClient`]: sonarr_core::SonarrClient
//! [`SonarrClient::request`]: sonarr_core::SonarrClient::request

use serde_json::{Value, json};
use sonarr_core::Method;
use sonarr_core::client::providers::{DownloadClient, ImportList, Indexer};
use sonarr_core::models;
use sonarr_core::requests::{Ids, ProviderBulkEdit};
use sonarr_core::testing::{InMemory, Recorded, RecordedBody};

use crate::common::{client_for, fixture, id, ids, memory, only_request};

/// The JSON body of `request`, which must be a `PUT` to `path`.
#[expect(clippy::panic, reason = "a request without a JSON body fails the test")]
fn put_body(request: Recorded, path: &str) -> Value {
    assert_eq!((request.method, request.path.as_str()), (Method::PUT, path));
    assert!(request.query.is_empty(), "{:?}", request.query);
    let RecordedBody::Json(body) = request.body else {
        panic!("expected a JSON body, got {:?}", request.body);
    };
    body
}

/// The v3 fixture `name` once per id in `ids`, carrying that id.
#[expect(
    clippy::indexing_slicing,
    reason = "every fixture passed is a JSON object, so indexing it inserts rather than panics"
)]
fn each_with_id(name: &str, ids: [i32; 2]) -> Value {
    ids.into_iter()
        .map(|id| {
            let mut resource = fixture("v3", name);
            resource["id"] = json!(id);
            resource
        })
        .collect()
}

/// An `InMemory` answering `PUT /api/v3/{kind}/bulk` with `reply`.
fn provider_bulk(reply: Value) -> InMemory {
    let memory = memory();
    memory.respond(Method::PUT, "/api/v3/{kind}/bulk", 202, reply);
    memory
}

#[tokio::test]
async fn custom_format_bulk_update_returns_each_updated_resource() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/{path}",
        202,
        each_with_id("custom_format", [1, 2]),
    );
    memory.respond(Method::PUT, "/{path}", 202, json!([]));
    let client = client_for(&memory);

    let resource = models::CustomFormatBulkResource {
        ids: Some(ids([1, 2])),
        ..Default::default()
    };
    let updated: Vec<models::CustomFormatResource> = client
        .request(Method::PUT, ["api", "v3", "customformat", "bulk"])
        .json(&serde_json::to_value(resource).unwrap())
        .send()
        .await
        .unwrap();

    assert_eq!(updated.len(), 2);
    assert_eq!(updated[0].id, Some(id(1)));
    assert_eq!(updated[1].id, Some(id(2)));

    let empty_resource = models::CustomFormatBulkResource {
        ids: Some(Vec::new()),
        ..Default::default()
    };
    let empty_updated: Vec<models::CustomFormatResource> = client
        .request(Method::PUT, ["api", "v3", "customformat", "bulk"])
        .json(&serde_json::to_value(empty_resource).unwrap())
        .send()
        .await
        .unwrap();

    assert_eq!(empty_updated, [] as [models::CustomFormatResource; 0]);
    let bodies: Vec<_> = memory
        .requests()
        .into_iter()
        .map(|request| put_body(request, "/api/v3/customformat/bulk")["ids"].clone())
        .collect();
    assert_eq!(bodies, [json!([1, 2]), json!([])]);
}

#[tokio::test]
async fn indexer_bulk_update_returns_each_updated_resource() {
    let memory = provider_bulk(each_with_id("indexer", [3, 4]));

    let resource = ProviderBulkEdit::new(
        Ids::new("ids", ids([3, 4])).unwrap(),
        None,
        models::IndexerBulkResource {
            enable_rss: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    let updated = client_for(&memory)
        .providers::<Indexer>()
        .bulk_edit(resource)
        .await
        .unwrap();

    assert_eq!(updated.len(), 2);
    assert_eq!(updated[0].id, Some(id(3)));
    assert_eq!(updated[1].id, Some(id(4)));
    let body = put_body(only_request(&memory), "/api/v3/indexer/bulk");
    assert_eq!(
        (&body["ids"], &body["enableRss"]),
        (&json!([3, 4]), &json!(true))
    );
}

#[tokio::test]
async fn indexer_bulk_update_returns_empty_vec_for_empty_array() {
    let memory = provider_bulk(json!([]));

    let resource = ProviderBulkEdit::new(
        Ids::new("ids", ids([1])).unwrap(),
        None,
        models::IndexerBulkResource {
            enable_rss: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    let updated = client_for(&memory)
        .providers::<Indexer>()
        .bulk_edit(resource)
        .await
        .unwrap();

    assert_eq!(updated, [] as [models::IndexerResource; 0]);
    put_body(only_request(&memory), "/api/v3/indexer/bulk");
}

#[tokio::test]
async fn download_client_bulk_update_returns_each_updated_resource() {
    let memory = provider_bulk(each_with_id("download_client", [5, 6]));

    let resource = ProviderBulkEdit::new(
        Ids::new("ids", ids([5, 6])).unwrap(),
        None,
        models::DownloadClientBulkResource {
            enable: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    let updated = client_for(&memory)
        .providers::<DownloadClient>()
        .bulk_edit(resource)
        .await
        .unwrap();

    assert_eq!(updated.len(), 2);
    assert_eq!(updated[0].id, Some(id(5)));
    assert_eq!(updated[1].id, Some(id(6)));
    let body = put_body(only_request(&memory), "/api/v3/downloadclient/bulk");
    assert_eq!(
        (&body["ids"], &body["enable"]),
        (&json!([5, 6]), &json!(true))
    );
}

#[tokio::test]
async fn download_client_bulk_update_returns_empty_vec_for_empty_array() {
    let memory = provider_bulk(json!([]));

    let resource = ProviderBulkEdit::new(
        Ids::new("ids", ids([1])).unwrap(),
        None,
        models::DownloadClientBulkResource {
            enable: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    let updated = client_for(&memory)
        .providers::<DownloadClient>()
        .bulk_edit(resource)
        .await
        .unwrap();

    assert_eq!(updated, [] as [models::DownloadClientResource; 0]);
    put_body(only_request(&memory), "/api/v3/downloadclient/bulk");
}

#[tokio::test]
async fn import_list_bulk_update_returns_each_updated_resource() {
    let memory = provider_bulk(each_with_id("import_list_trakt", [7, 8]));

    let resource = ProviderBulkEdit::new(
        Ids::new("ids", ids([7, 8])).unwrap(),
        None,
        models::ImportListBulkResource {
            enable_automatic_add: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    let updated = client_for(&memory)
        .providers::<ImportList>()
        .bulk_edit(resource)
        .await
        .unwrap();

    assert_eq!(updated.len(), 2);
    assert_eq!(updated[0].id, Some(id(7)));
    assert_eq!(updated[1].id, Some(id(8)));
    let body = put_body(only_request(&memory), "/api/v3/importlist/bulk");
    assert_eq!(
        (&body["ids"], &body["enableAutomaticAdd"]),
        (&json!([7, 8]), &json!(true))
    );
}

#[tokio::test]
async fn import_list_bulk_update_returns_empty_vec_for_empty_array() {
    let memory = provider_bulk(json!([]));

    let resource = ProviderBulkEdit::new(
        Ids::new("ids", ids([1])).unwrap(),
        None,
        models::ImportListBulkResource {
            enable_automatic_add: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    let updated = client_for(&memory)
        .providers::<ImportList>()
        .bulk_edit(resource)
        .await
        .unwrap();

    assert_eq!(updated, [] as [models::ImportListResource; 0]);
    put_body(only_request(&memory), "/api/v3/importlist/bulk");
}
