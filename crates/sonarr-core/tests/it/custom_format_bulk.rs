//! Custom-format bulk edit and bulk delete on [`SonarrClient`](sonarr_core::SonarrClient).

use crate::common::{client_for, fixture, id, ids, memory, only_request};
use serde_json::json;
use sonarr_core::testing::{Canned, RecordedBody};
use sonarr_core::{Error, Method};

fn custom_format_json(id: i32, name: &str) -> serde_json::Value {
    let mut body = fixture("v3", "custom_format");
    if let Some(object) = body.as_object_mut() {
        object.insert("id".to_owned(), json!(id));
        object.insert("name".to_owned(), json!(name));
    }
    body
}

#[tokio::test]
async fn bulk_edit_sends_ids_and_flag_and_parses_the_array() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/customformat/bulk",
        202,
        json!([custom_format_json(1, "x265"), custom_format_json(2, "HDR")]),
    );

    let updated = client_for(&memory)
        .custom_formats()
        .bulk_edit(ids([1, 2]), true)
        .await
        .unwrap();
    let ids: Vec<_> = updated.iter().map(|cf| cf.id).collect();
    assert_eq!(ids, vec![Some(id(1)), Some(id(2))]);
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::PUT, "/api/v3/customformat/bulk")
    );
    assert_eq!(
        request.body,
        RecordedBody::Json(json!({"ids": [1, 2], "includeCustomFormatWhenRenaming": true}))
    );
}

#[tokio::test]
async fn bulk_delete_sends_only_ids() {
    let memory = memory();
    memory.respond_with(
        Method::DELETE,
        "/api/v3/customformat/bulk",
        Canned::text(200, ""),
    );

    client_for(&memory)
        .custom_formats()
        .bulk_delete(ids([1, 2]))
        .await
        .unwrap();
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::DELETE, "/api/v3/customformat/bulk")
    );
    assert_eq!(request.body, RecordedBody::Json(json!({"ids": [1, 2]})));
}

#[tokio::test]
async fn bulk_edit_rejection_surfaces_as_api_error() {
    let memory = memory();
    memory.respond_with(
        Method::PUT,
        "/api/v3/customformat/bulk",
        Canned::text(400, "synthetic rejection"),
    );

    let err = client_for(&memory)
        .custom_formats()
        .bulk_edit(ids([1]), false)
        .await
        .unwrap_err();
    let Error::Api(api) = err else {
        panic!("unexpected error: {err:?}");
    };
    let (status, message) = (api.status(), api.message().to_owned());
    assert_eq!(status, 400);
    assert!(
        message.contains("synthetic rejection"),
        "message: {message}"
    );
    assert_eq!(only_request(&memory).path, "/api/v3/customformat/bulk");
}

#[tokio::test]
async fn empty_ids_are_rejected_before_any_request() {
    let memory = memory();
    let client = client_for(&memory);

    let edit = client.custom_formats().bulk_edit(vec![], true).await;
    let delete = client.custom_formats().bulk_delete(vec![]).await;

    for err in [edit.map(drop).unwrap_err(), delete.unwrap_err()] {
        assert!(
            matches!(err, Error::InvalidInput { .. }),
            "unexpected error: {err:?}"
        );
    }
    assert_eq!(memory.requests(), Vec::new());
}
