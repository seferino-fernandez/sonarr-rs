//! Tests for the raw [`SonarrClient::request`] builder reaching `/api/v5`
//! paths through its segments, with or without the `v5` feature.

use sonarr_core::testing::{Canned, Recorded, RecordedBody, UNMATCHED_STATUS};
use sonarr_core::{Error, Method};

use crate::common::{client_for, memory, only_request};

/// `pairs` as owned query pairs, as [`Recorded::query`] holds them.
fn pairs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|&(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}

#[tokio::test]
async fn raw_v5_request_sends_the_path_under_the_v5_base() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/{path}",
        200,
        serde_json::json!([{"name": "RSS Sync"}]),
    );
    let tasks: serde_json::Value = client_for(&memory)
        .request(Method::GET, ["api", "v5", "system", "task"])
        .send()
        .await
        .unwrap();
    assert_eq!(tasks, serde_json::json!([{"name": "RSS Sync"}]));
    assert_eq!(only_request(&memory).path, "/api/v5/system/task");
}

#[tokio::test]
async fn raw_v5_request_429_reports_the_retry_after_header_as_rate_limited() {
    let memory = memory();
    memory.respond_with(
        Method::GET,
        "/{path}",
        Canned::text(429, "").header("Retry-After", "7"),
    );
    let err = client_for(&memory)
        .request(Method::GET, ["api", "v5", "system", "task"])
        .send::<serde_json::Value>()
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after, .. } if retry_after == std::time::Duration::from_secs(7)
        ),
        "{err:?}"
    );
    assert_eq!(only_request(&memory).path, "/api/v5/system/task");
}

#[tokio::test]
async fn raw_v5_request_maps_a_non_success_status_like_a_v3_one() {
    let memory = memory();
    memory.respond_with(Method::GET, "/{path}", Canned::text(500, "boom"));
    let client = client_for(&memory);
    let v3 = client
        .request(Method::GET, ["api", "v3", "system", "task"])
        .send::<serde_json::Value>()
        .await
        .unwrap_err();
    let v5 = client
        .request(Method::GET, ["api", "v5", "system", "task"])
        .send::<serde_json::Value>()
        .await
        .unwrap_err();
    assert!(
        matches!(&v5, Error::Api(api) if api.status() == 500 && api.message() == "boom"),
        "{v5:?}"
    );
    assert!(
        matches!(&v3, Error::Api(api) if api.status() == 500 && api.message() == "boom"),
        "{v3:?}"
    );
    assert_eq!(v5.to_string(), v3.to_string());
    let paths: Vec<_> = memory.requests().into_iter().map(|r| r.path).collect();
    assert_eq!(paths, ["/api/v3/system/task", "/api/v5/system/task"]);
}

#[tokio::test]
async fn raw_v5_request_decodes_an_empty_success_body_as_unit() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/{path}", Canned::text(204, ""));
    client_for(&memory)
        .request(Method::DELETE, ["api", "v5", "blocklist", "7"])
        .send::<()>()
        .await
        .unwrap();
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::DELETE, "/api/v5/blocklist/7")
    );
}

#[tokio::test]
async fn raw_v5_request_sends_a_repeated_query_key_and_a_json_body() {
    let memory = memory();
    memory.respond(Method::POST, "/{path}", 200, serde_json::json!([]));
    let body = serde_json::json!({"seriesIds": [1, 2]});
    client_for(&memory)
        .request(Method::POST, ["api", "v5", "series", "bulk"])
        .query(&[("seriesId", "1"), ("seriesId", "2")])
        .json(&body)
        .send::<serde_json::Value>()
        .await
        .unwrap();
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v5/series/bulk");
    assert_eq!(
        request.query,
        pairs(&[("seriesId", "1"), ("seriesId", "2")])
    );
    assert_eq!(request.body, RecordedBody::Json(body));
}

#[tokio::test]
async fn write_to_streams_the_body_into_the_writer() {
    let memory = memory();
    memory.respond_with(
        Method::GET,
        "/{path}",
        Canned::text(200, "line one\nline two\n"),
    );
    let mut sink = Vec::new();
    let written = client_for(&memory)
        .request(Method::GET, ["api", "v5", "log", "file", "sonarr.txt"])
        .write_to(&mut sink)
        .await
        .unwrap();
    assert_eq!(written, 18);
    assert_eq!(sink, b"line one\nline two\n");
    assert_eq!(only_request(&memory).path, "/api/v5/log/file/sonarr.txt");
}

#[tokio::test]
async fn a_body_that_cannot_be_json_is_refused_before_any_request() {
    let memory = memory();
    let unserializable = std::collections::HashMap::from([((1, 2), "pair keys are not JSON")]);
    let error = client_for(&memory)
        .request(Method::POST, ["api", "v5", "tag"])
        .json(&unserializable)
        .send::<()>()
        .await
        .unwrap_err();
    assert!(
        matches!(&error, Error::InvalidInput { field, .. } if field == "body"),
        "{error:?}"
    );
    assert_eq!(memory.requests(), []);
}

#[tokio::test]
async fn query_pairs_accumulate_across_calls() {
    let memory = memory();
    memory.respond(Method::GET, "/{path}", 200, serde_json::json!({}));
    let page = String::from("1");
    client_for(&memory)
        .request(Method::GET, ["api", "v5", "history"])
        .query(&[("page", page)])
        .query(&[("sortKey", "date"), ("sortKey", "id")])
        .send::<serde_json::Value>()
        .await
        .unwrap();
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v5/history");
    assert_eq!(
        request.query,
        pairs(&[("page", "1"), ("sortKey", "date"), ("sortKey", "id")])
    );
}

#[tokio::test]
async fn raw_requests_are_recorded_under_the_path_template_in_memory() {
    let memory = memory();
    memory.respond(Method::PUT, "/{path}", 200, serde_json::json!({"ok": true}));
    let answered: serde_json::Value = client_for(&memory)
        .request(Method::PUT, ["api", "v5", "a b"])
        .query(&[("z", "1"), ("a", "2"), ("z", "3")])
        .json(&serde_json::json!({"name": "x"}))
        .send()
        .await
        .unwrap();
    assert_eq!(answered, serde_json::json!({"ok": true}));
    let error = client_for(&memory)
        .request(Method::GET, ["api", "v3", "tag"])
        .send::<serde_json::Value>()
        .await
        .unwrap_err();
    assert!(
        matches!(&error, Error::Api(api) if api.status() == UNMATCHED_STATUS
            && api.message().contains("GET /{path}")),
        "{error:?}"
    );
    assert_eq!(
        memory.requests(),
        [
            Recorded {
                method: Method::PUT,
                route: "/{path}",
                path: "/api/v5/a%20b".to_owned(),
                query: pairs(&[("z", "1"), ("a", "2"), ("z", "3")]),
                body: RecordedBody::Json(serde_json::json!({"name": "x"})),
            },
            Recorded {
                method: Method::GET,
                route: "/{path}",
                path: "/api/v3/tag".to_owned(),
                query: Vec::new(),
                body: RecordedBody::None,
            },
        ]
    );
}
