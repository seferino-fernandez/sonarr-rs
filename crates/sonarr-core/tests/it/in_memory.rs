use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;
use sonarr_core::models::{BackupId, SeriesId};
use sonarr_core::testing::{Canned, InMemory, Queued, RecordedBody, UNMATCHED_STATUS};
use sonarr_core::{Error, Method, SecretString, SonarrClient};

use crate::common::{client_for, id};

fn api_status(error: &Error) -> Option<(u16, &str)> {
    if let Error::Api(api) = error {
        Some((api.status(), api.message()))
    } else {
        None
    }
}

#[tokio::test]
async fn queued_responses_answer_in_order_and_the_last_repeats() {
    let memory = InMemory::new();
    for title in ["first", "second"] {
        memory.respond(
            Method::GET,
            "/api/v3/series/{id}",
            200,
            json!({"title": title}),
        );
    }
    let client = client_for(&memory);
    let mut titles = Vec::new();
    for _ in 0..3 {
        let series = client.series().get(id::<SeriesId>(7)).await.unwrap();
        titles.extend(series.title);
    }
    assert_eq!(titles, ["first", "second", "second"]);
    let paths: Vec<_> = memory.requests().into_iter().map(|r| r.path).collect();
    assert_eq!(paths, ["/api/v3/series/7"; 3]);
}

#[tokio::test]
async fn responses_are_keyed_by_method_as_well_as_route() {
    let memory = InMemory::new();
    memory.respond(Method::DELETE, "/api/v3/series/{id}", 200, json!(null));
    let error = client_for(&memory)
        .series()
        .get(id::<SeriesId>(7))
        .await
        .unwrap_err();
    assert_eq!(
        api_status(&error),
        Some((
            UNMATCHED_STATUS,
            "InMemory has no response queued for GET /api/v3/series/{id}"
        )),
        "{error:?}"
    );
    assert_eq!(
        memory.requests().len(),
        1,
        "the unmatched request is recorded"
    );
}

#[tokio::test]
async fn an_unusable_status_or_body_answers_599_saying_why() {
    let memory = InMemory::new();
    memory.respond(Method::GET, "/api/v3/system/status", 1000, json!({}));
    let error = client_for(&memory).system().status().await.unwrap_err();
    assert_eq!(
        api_status(&error),
        Some((UNMATCHED_STATUS, "InMemory cannot answer with status 1000"))
    );

    let mut unserializable = std::collections::HashMap::new();
    unserializable.insert((1, 2), 3);
    let canned = Canned::json(200, &unserializable);
    let fallback = Canned::text(UNMATCHED_STATUS, "x");
    assert_ne!(canned, fallback);
    memory.respond_with(Method::GET, "/api/v3/health", canned);
    let unserialized = client_for(&memory).system().health().await.unwrap_err();
    let (status, message) = api_status(&unserialized).unwrap();
    assert_eq!(status, UNMATCHED_STATUS);
    assert!(
        message.starts_with("InMemory cannot serialize the response body: "),
        "{message}"
    );
}

#[tokio::test]
async fn non_2xx_answers_map_to_errors_like_a_server_would() {
    let memory = InMemory::new();
    memory.respond(
        Method::GET,
        "/api/v3/series/{id}",
        404,
        json!({"message": "NotFound"}),
    );
    memory.respond_with(
        Method::GET,
        "/api/v3/system/status",
        Canned::text(429, "").header("Retry-After", "7"),
    );
    memory.respond_with(
        Method::GET,
        "/api/v3/health",
        Canned::text(302, "").header("Location", "https://elsewhere.test/login?key=x"),
    );
    let client = client_for(&memory);
    let missing = client.series().get(id::<SeriesId>(7)).await.unwrap_err();
    assert!(
        matches!(&missing, Error::NotFound { kind: "Series", id } if id == "7"),
        "{missing:?}"
    );
    let limited = client.system().status().await.unwrap_err();
    assert!(
        matches!(limited, Error::RateLimited { retry_after } if retry_after == Duration::from_secs(7)),
        "{limited:?}"
    );
    let redirected = client.system().health().await.unwrap_err();
    assert!(
        matches!(
            &redirected,
            Error::Redirected { status: 302, location: Some(location) }
                if location == "https://elsewhere.test"
        ),
        "{redirected:?}"
    );
}

#[tokio::test]
async fn headers_reach_the_client_and_invalid_ones_are_dropped() {
    let memory = InMemory::new();
    memory.respond_with(
        Method::GET,
        "/api",
        Canned::json(200, &json!({"current": "v3"}))
            .header("bad header", "x")
            .header("X-Application-Version", "4.0.15.2941"),
    );
    let info = client_for(&memory).system().server_info().await.unwrap();
    assert_eq!(info.app_version.as_deref(), Some("4.0.15.2941"));
    assert_eq!(info.api_current.as_deref(), Some("v3"));
}

#[tokio::test]
async fn an_upload_is_recorded_as_its_multipart_file() {
    let memory = InMemory::new();
    memory.respond(
        Method::POST,
        "/api/v3/system/backup/restore/upload",
        200,
        json!({"restartRequired": true}),
    );
    let restored = client_for(&memory)
        .backups()
        .upload_restore(&b"archive bytes"[..], "backup.zip")
        .await
        .unwrap();
    assert_eq!(restored.restart_required, Some(true));
    let [request] = memory.requests().try_into().unwrap();
    assert_eq!(
        request.body,
        RecordedBody::Multipart {
            field: "restore".to_owned(),
            file_name: "backup.zip".to_owned(),
            bytes: b"archive bytes".to_vec(),
        }
    );
}

#[tokio::test]
async fn a_failing_upload_reader_is_an_io_error() {
    struct Failing;
    impl tokio::io::AsyncRead for Failing {
        fn poll_read(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
            _: &mut tokio::io::ReadBuf<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Ready(Err(std::io::Error::other("disk gone")))
        }
    }
    let memory = InMemory::new();
    let error = client_for(&memory)
        .backups()
        .upload_restore(Failing, "backup.zip")
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Io(_)), "{error:?}");
    assert_eq!(memory.requests().len(), 0);
}

#[tokio::test]
async fn a_download_streams_the_canned_body() {
    let memory = InMemory::new();
    memory.respond_with(
        Method::GET,
        "/api/v3/log/file/{filename}",
        Canned::text(200, "one\ntwo\n"),
    );
    let mut out = Vec::new();
    let written = client_for(&memory)
        .logs()
        .file("sonarr.txt")
        .write_to(&mut out)
        .await
        .unwrap();
    assert_eq!((written, out.as_slice()), (8, &b"one\ntwo\n"[..]));
}

#[tokio::test]
async fn the_builder_defaults_and_keeps_what_was_set() {
    let memory = InMemory::new();
    memory.respond(
        Method::DELETE,
        "/api/v3/system/backup/{id}",
        200,
        json!(null),
    );
    let defaulted = SonarrClient::builder()
        .in_memory(memory.clone())
        .build()
        .unwrap();
    assert!(format!("{defaulted:?}").contains("http://sonarr.test/"));
    assert_eq!(
        defaulted.secrets().redact_text("in-memory-api-key"),
        "********"
    );

    let prefixed = SonarrClient::builder()
        .base_url("http://h/sonarr")
        .api_key(SecretString::from("explicit-key"))
        .in_memory(memory.clone())
        .build()
        .unwrap();
    assert_eq!(prefixed.secrets().redact_text("explicit-key"), "********");
    prefixed.backups().delete(id::<BackupId>(5)).await.unwrap();
    let [request] = memory.requests().try_into().unwrap();
    assert_eq!(request.path, "/sonarr/api/v3/system/backup/5");
}

#[tokio::test]
async fn an_http_client_set_after_in_memory_replaces_it() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let memory = InMemory::new();
    let client = SonarrClient::builder()
        .in_memory(memory.clone())
        .base_url(format!("http://{address}").as_str())
        .http_client(reqwest::Client::builder())
        .build()
        .unwrap();
    let error = client.system().status().await.unwrap_err();
    assert!(api_status(&error).is_none(), "{error:?}");
    assert_eq!(memory.requests().len(), 0);
}

#[test]
fn a_check_sees_every_response_queued_on_any_clone() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    let memory = InMemory::new().checking(move |queued: Queued<'_>| {
        log.lock().unwrap().push((
            queued.method.clone(),
            queued.route.to_owned(),
            queued.status,
            queued.body.to_vec(),
        ));
    });
    let other = memory.clone();
    std::thread::spawn(move || {
        other.respond(Method::GET, "/api/v3/series/{id}", 200, json!({"id": 7}));
    })
    .join()
    .unwrap();
    memory.respond_with(
        Method::DELETE,
        "/api/v3/tag/{id}",
        Canned::text(404, "gone"),
    );
    assert_eq!(
        *seen.lock().unwrap(),
        [
            (
                Method::GET,
                "/api/v3/series/{id}".to_owned(),
                200,
                br#"{"id":7}"#.to_vec()
            ),
            (
                Method::DELETE,
                "/api/v3/tag/{id}".to_owned(),
                404,
                b"gone".to_vec()
            ),
        ]
    );
}

#[test]
#[should_panic(expected = "rejected")]
fn a_check_that_panics_rejects_the_response() {
    let memory = InMemory::new().checking(|_| panic!("rejected"));
    memory.respond(Method::GET, "/api/v3/health", 200, json!([]));
}

#[test]
fn debug_says_whether_responses_are_checked() {
    assert!(format!("{:?}", InMemory::new()).contains("checked: false"));
    assert!(format!("{:?}", InMemory::new().checking(|_| ())).contains("checked: true"));
}
