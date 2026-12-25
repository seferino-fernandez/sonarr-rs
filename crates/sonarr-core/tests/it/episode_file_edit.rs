//! Integration tests for [`EpisodeFiles::update`],
//! [`EpisodeFiles::bulk_edit`] and [`EpisodeFiles::bulk_delete`].
//!
//! [`EpisodeFiles::update`]: sonarr_core::client::EpisodeFiles::update
//! [`EpisodeFiles::bulk_edit`]: sonarr_core::client::EpisodeFiles::bulk_edit
//! [`EpisodeFiles::bulk_delete`]: sonarr_core::client::EpisodeFiles::bulk_delete

use serde_json::{Value, json};
use sonarr_core::testing::{Canned, RecordedBody};
use sonarr_core::{Error, Method, models};

use crate::common::{client_for, fixture, id, ids, linked, memory, only_request};

/// An `EpisodeFileResource` as Sonarr returns it from `GET /episodefile`.
#[expect(
    clippy::indexing_slicing,
    reason = "the fixture is a JSON object, so indexing it inserts rather than panics"
)]
fn episode_file(id: i32, series_id: i32, relative_path: &str) -> Value {
    let mut file = fixture("v3", "episode_file");
    file["id"] = json!(id);
    file["seriesId"] = json!(series_id);
    file["relativePath"] = json!(relative_path);
    file["path"] = json!(format!("/tv/Series {series_id}/{relative_path}"));
    file
}

fn assert_bad_request(error: &Error, expected: &str) {
    assert!(
        matches!(error, Error::InvalidInput { message, .. } if message == expected),
        "expected Error::InvalidInput {expected:?}, got {error:?}"
    );
}

/// Runs a bulk delete of `targets`, the lookup answering `files` and each
/// per-series delete answering the next of `delete_statuses`, then checks
/// one lookup of every id went out followed by one delete per body in
/// `deletes`, in order.
#[expect(
    clippy::expect_used,
    reason = "a bulk delete that sends no lookup fails the test"
)]
async fn bulk_delete(
    targets: &[i32],
    files: Value,
    delete_statuses: &[u16],
    deletes: &[Value],
) -> sonarr_core::Result<()> {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/episodefile", 200, files);
    for &status in delete_statuses {
        memory.respond_with(
            Method::DELETE,
            "/api/v3/episodefile/bulk",
            Canned::text(status, ""),
        );
    }
    let result = client_for(&memory)
        .episode_files()
        .bulk_delete(targets.iter().copied().map(id).collect())
        .await;

    let requests = memory.requests();
    let (lookup, sent) = requests.split_first().expect("a lookup request");
    assert_eq!(
        (&lookup.method, lookup.path.as_str(), &lookup.body),
        (&Method::GET, "/api/v3/episodefile", &RecordedBody::None)
    );
    let lookup_query: Vec<_> = targets
        .iter()
        .map(|id| ("episodeFileIds".to_owned(), id.to_string()))
        .collect();
    assert_eq!(lookup.query, lookup_query);
    let sent: Vec<_> = sent
        .iter()
        .map(|request| {
            assert_eq!(
                (&request.method, request.path.as_str()),
                (&Method::DELETE, "/api/v3/episodefile/bulk")
            );
            assert!(request.query.is_empty(), "{:?}", request.query);
            request.body.clone()
        })
        .collect();
    let expected: Vec<_> = deletes.iter().cloned().map(RecordedBody::Json).collect();
    assert_eq!(
        sent, expected,
        "groups follow each series' first appearance"
    );
    result
}

#[tokio::test]
async fn update_puts_to_the_body_id_and_parses_the_202() {
    let memory = memory();
    let mut updated = episode_file(101, 1, "Season 01/Show - S01E01.mkv");
    updated["releaseGroup"] = "FLUX".into();
    memory.respond(Method::PUT, "/api/v3/episodefile/{id}", 202, updated);

    let mut file: models::EpisodeFileResource =
        serde_json::from_value(episode_file(101, 1, "Season 01/Show - S01E01.mkv")).unwrap();
    file.release_group = Some("FLUX".to_owned());
    let result = client_for(&memory)
        .episode_files()
        .update(file)
        .await
        .unwrap();

    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::PUT, "/api/v3/episodefile/101")
    );
    let RecordedBody::Json(body) = request.body else {
        panic!("expected a JSON body, got {:?}", request.body);
    };
    assert_eq!(
        (&body["id"], &body["releaseGroup"]),
        (&json!(101), &json!("FLUX"))
    );
    assert_eq!(result.id, Some(id(101)));
    assert_eq!(result.series_id, Some(linked(1)));
    assert_eq!(result.release_group, Some("FLUX".to_owned()));
}

#[tokio::test]
async fn update_without_an_id_fails_before_any_request() {
    let memory = memory();

    let mut file: models::EpisodeFileResource =
        serde_json::from_value(episode_file(101, 1, "Season 01/Show - S01E01.mkv")).unwrap();
    file.id = None;
    let error = client_for(&memory)
        .episode_files()
        .update(file)
        .await
        .unwrap_err();

    assert_bad_request(&error, "episode file has no id; cannot target the update");
    assert_eq!(memory.requests(), []);
}

#[tokio::test]
async fn bulk_update_puts_the_array_and_returns_the_parsed_array() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/episodefile/bulk",
        202,
        json!([
            episode_file(101, 1, "Season 01/Show - S01E01.mkv"),
            episode_file(205, 2, "Season 01/Other - S01E01.mkv")
        ]),
    );

    let sparse = |id| models::EpisodeFileResource {
        id: Some(id),
        release_group: Some("FLUX".to_owned()),
        ..models::EpisodeFileResource::default()
    };
    let updated = client_for(&memory)
        .episode_files()
        .bulk_edit(vec![sparse(id(101)), sparse(id(205))])
        .await
        .unwrap();

    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str(), request.body),
        (
            Method::PUT,
            "/api/v3/episodefile/bulk",
            RecordedBody::Json(json!([
                {"id": 101, "releaseGroup": "FLUX"},
                {"id": 205, "releaseGroup": "FLUX"}
            ]))
        )
    );
    let ids: Vec<_> = updated.iter().map(|file| file.id).collect();
    assert_eq!(ids, [Some(id(101)), Some(id(205))]);
    let series: Vec<_> = updated.iter().map(|file| file.series_id).collect();
    assert_eq!(series, [Some(linked(1)), Some(linked(2))]);
}

#[tokio::test]
async fn bulk_update_with_an_empty_array_fails_before_any_request() {
    let memory = memory();

    let error = client_for(&memory)
        .episode_files()
        .bulk_edit(Vec::new())
        .await
        .unwrap_err();

    assert_bad_request(
        &error,
        "episode file bulk update needs at least one episode file",
    );
    assert_eq!(memory.requests(), []);
}

#[tokio::test]
async fn bulk_delete_of_one_series_sends_one_lookup_and_one_delete_of_only_the_ids() {
    bulk_delete(
        &[101, 102],
        json!([
            episode_file(101, 1, "Season 01/Show - S01E01.mkv"),
            episode_file(102, 1, "Season 01/Show - S01E02.mkv")
        ]),
        &[200],
        &[json!({"episodeFileIds": [101, 102]})],
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn bulk_delete_across_two_series_sends_one_delete_per_series() {
    bulk_delete(
        &[101, 205, 102],
        json!([
            episode_file(101, 1, "Season 01/Show - S01E01.mkv"),
            episode_file(102, 1, "Season 01/Show - S01E02.mkv"),
            episode_file(205, 2, "Season 01/Other - S01E01.mkv")
        ]),
        &[200],
        &[
            json!({"episodeFileIds": [101, 102]}),
            json!({"episodeFileIds": [205]}),
        ],
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn bulk_delete_ids_the_lookup_did_not_return_join_the_first_group() {
    bulk_delete(
        &[999, 205, 101],
        json!([
            episode_file(205, 2, "Season 01/Other - S01E01.mkv"),
            episode_file(101, 1, "Season 01/Show - S01E01.mkv")
        ]),
        &[200],
        &[
            json!({"episodeFileIds": [999, 205]}),
            json!({"episodeFileIds": [101]}),
        ],
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn bulk_delete_with_no_id_found_sends_every_id_in_one_delete() {
    bulk_delete(
        &[998, 999, 998],
        json!([]),
        &[200],
        &[json!({"episodeFileIds": [998, 999, 998]})],
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn bulk_delete_with_no_ids_fails_before_any_request() {
    let memory = memory();

    let error = client_for(&memory)
        .episode_files()
        .bulk_delete(Vec::new())
        .await
        .unwrap_err();

    assert_bad_request(&error, "episode file bulk delete needs at least one id");
    assert_eq!(memory.requests(), []);
}

#[tokio::test]
async fn bulk_delete_lookup_failure_is_returned_unchanged_without_deleting() {
    let memory = memory();
    memory.respond_with(
        Method::GET,
        "/api/v3/episodefile",
        Canned::text(500, "lookup failed"),
    );
    memory.respond_with(
        Method::DELETE,
        "/api/v3/episodefile/bulk",
        Canned::text(200, ""),
    );

    let error = client_for(&memory)
        .episode_files()
        .bulk_delete(ids([101]))
        .await
        .unwrap_err();

    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::GET, "/api/v3/episodefile")
    );
    let Error::Api(api) = error else {
        panic!("expected Error::Api, got {error:?}");
    };
    assert_eq!((api.status(), api.message()), (500, "lookup failed"));
}

#[tokio::test]
async fn bulk_delete_first_group_failure_is_returned_unchanged() {
    let error = bulk_delete(
        &[101, 205],
        json!([
            episode_file(101, 1, "Season 01/Show - S01E01.mkv"),
            episode_file(205, 2, "Season 01/Other - S01E01.mkv")
        ]),
        &[500, 200],
        &[json!({"episodeFileIds": [101]})],
    )
    .await
    .unwrap_err();

    let Error::Api(api) = error else {
        panic!("expected Error::Api, got {error:?}");
    };
    assert_eq!(api.status(), 500);
}

#[tokio::test]
async fn bulk_delete_later_group_failure_names_the_ids_already_deleted() {
    let error = bulk_delete(
        &[101, 102, 205],
        json!([
            episode_file(101, 1, "Season 01/Show - S01E01.mkv"),
            episode_file(102, 1, "Season 01/Show - S01E02.mkv"),
            episode_file(205, 2, "Season 01/Other - S01E01.mkv")
        ]),
        &[200, 500],
        &[
            json!({"episodeFileIds": [101, 102]}),
            json!({"episodeFileIds": [205]}),
        ],
    )
    .await
    .unwrap_err();

    let Error::PartialBulkDelete {
        deleted_ids,
        source,
    } = error
    else {
        panic!("expected Error::PartialBulkDelete, got {error:?}");
    };
    assert_eq!(deleted_ids, [101, 102]);
    assert!(
        matches!(*source, Error::Api(ref api) if api.status() == 500),
        "{source:?}"
    );
}

#[tokio::test]
async fn bulk_delete_failure_after_two_groups_accumulates_both_and_sends_no_later_group() {
    let error = bulk_delete(
        &[101, 205, 102, 307, 401],
        json!([
            episode_file(101, 1, "Season 01/Show - S01E01.mkv"),
            episode_file(102, 1, "Season 01/Show - S01E02.mkv"),
            episode_file(205, 2, "Season 01/Other - S01E01.mkv"),
            episode_file(307, 3, "Season 01/Third - S01E01.mkv"),
            episode_file(401, 4, "Season 01/Fourth - S01E01.mkv")
        ]),
        &[200, 200, 500, 200],
        &[
            json!({"episodeFileIds": [101, 102]}),
            json!({"episodeFileIds": [205]}),
            json!({"episodeFileIds": [307]}),
        ],
    )
    .await
    .unwrap_err();

    let Error::PartialBulkDelete {
        deleted_ids,
        source,
    } = error
    else {
        panic!("expected Error::PartialBulkDelete, got {error:?}");
    };
    assert_eq!(
        deleted_ids,
        [101, 102, 205],
        "every succeeded group, in send order"
    );
    assert!(
        matches!(*source, Error::Api(ref api) if api.status() == 500),
        "{source:?}"
    );
}
