//! What every request shares, whichever method sends it: authentication
//! headers, URLs, redirects, rate limits, status and decode errors, error
//! bodies, timeouts, proxies and tracing, against a `wiremock` server.

use std::future::Future;

use sonarr_core::client::settings::NamingExamplesQuery;
use sonarr_core::env::MapEnv;
use sonarr_core::error::ConfigError;
use sonarr_core::{Config, ConfigOverrides, Error, Method, SecretString, SonarrClient};
use wiremock::matchers::{any, body_json, header, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

use crate::common::API_KEY as KEY;
use crate::common::{client_for_url, id, received, run_alone};

/// `GET /api/v3/customformat/schema` answered by `response`.
async fn custom_format_schema_answering(response: ResponseTemplate) -> Result<(), Error> {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/customformat/schema"))
        .respond_with(response)
        .expect(1)
        .mount(&server)
        .await;
    client_for_url(&server.uri())
        .custom_formats()
        .schema()
        .await
        .map(drop)
}

// ----- Retry-After ---------------------------------------------------------

#[tokio::test]
async fn a_429_reports_the_retry_after_header() {
    let err = custom_format_schema_answering(
        ResponseTemplate::new(429).insert_header("Retry-After", "7"),
    )
    .await
    .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after } if retry_after == std::time::Duration::from_secs(7)
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn a_429_without_retry_after_uses_the_documented_default() {
    let err = custom_format_schema_answering(ResponseTemplate::new(429))
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after } if retry_after == std::time::Duration::from_secs(60)
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn a_429_whose_retry_after_is_a_future_http_date_waits_until_that_date() {
    let err = custom_format_schema_answering(
        ResponseTemplate::new(429).insert_header("Retry-After", "Wed, 21 Oct 2099 07:28:00 GMT"),
    )
    .await
    .unwrap_err();
    let Error::RateLimited { retry_after } = err else {
        panic!("expected RateLimited, got {err:?}");
    };
    // Decades away, whenever the test runs before 2099.
    assert!(
        retry_after > std::time::Duration::from_hours(24 * 365 * 10),
        "{retry_after:?}"
    );
}

#[tokio::test]
async fn a_429_whose_retry_after_is_garbage_uses_the_documented_default() {
    let err = custom_format_schema_answering(
        ResponseTemplate::new(429).insert_header("Retry-After", "soon"),
    )
    .await
    .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after } if retry_after == std::time::Duration::from_secs(60)
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn every_migrated_path_reports_the_retry_after_header() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "7"))
        .mount(&server)
        .await;
    let client = client_for_url(&server.uri());

    let errors = [
        client.system().api_info().await.map(drop),
        client.system().server_info().await.map(drop),
        client
            .commands()
            .run(sonarr_core::requests::CommandRequest::new("RssSync", None).unwrap())
            .await
            .map(drop),
        client
            .settings::<sonarr_core::client::settings::Naming>()
            .examples(NamingExamplesQuery::default())
            .await
            .map(drop),
        client
            .providers::<sonarr_core::client::providers::Indexer>()
            .test_all()
            .await
            .map(drop),
        client
            .providers::<sonarr_core::client::providers::Indexer>()
            .list()
            .await
            .map(drop),
        client
            .request(Method::GET, ["api", "v3", "system", "task"])
            .send::<serde_json::Value>()
            .await
            .map(drop),
    ];
    for (index, result) in errors.into_iter().enumerate() {
        let err = result.unwrap_err();
        assert!(
            matches!(
                err,
                Error::RateLimited { retry_after } if retry_after == std::time::Duration::from_secs(7)
            ),
            "path {index}: {err:?}"
        );
    }
}

#[tokio::test]
async fn quality_profiles_429_reports_the_retry_after_header_as_rate_limited() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/qualityprofile"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "7"))
        .expect(1)
        .mount(&server)
        .await;

    let err = client_for_url(&server.uri())
        .quality_profiles()
        .list()
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after } if retry_after == std::time::Duration::from_secs(7)
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn system_status_429_reports_the_retry_after_header_as_rate_limited() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/system/status"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "7"))
        .expect(1)
        .mount(&server)
        .await;

    let err = client_for_url(&server.uri())
        .system()
        .status()
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after } if retry_after == std::time::Duration::from_secs(7)
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn root_folders_429_reports_the_retry_after_header_as_rate_limited() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/rootfolder"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "7"))
        .expect(1)
        .mount(&server)
        .await;

    let err = client_for_url(&server.uri())
        .root_folders()
        .list()
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after } if retry_after == std::time::Duration::from_secs(7)
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn series_list_429_reports_the_retry_after_header_as_rate_limited() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/series"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "7"))
        .expect(1)
        .mount(&server)
        .await;

    let err = client_for_url(&server.uri())
        .series()
        .list(None, None)
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after } if retry_after == std::time::Duration::from_secs(7)
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn tags_429_reports_the_retry_after_header_as_rate_limited() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/tag"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "7"))
        .expect(1)
        .mount(&server)
        .await;

    let err = client_for_url(&server.uri())
        .tags()
        .list()
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after } if retry_after == std::time::Duration::from_secs(7)
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn queue_status_429_reports_the_retry_after_header_as_rate_limited() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/queue/status"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "7"))
        .expect(1)
        .mount(&server)
        .await;

    let err = client_for_url(&server.uri())
        .queue()
        .status()
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after } if retry_after == std::time::Duration::from_secs(7)
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn release_search_429_reports_the_retry_after_header_as_rate_limited() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/release"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "7"))
        .expect(1)
        .mount(&server)
        .await;

    let err = client_for_url(&server.uri())
        .releases()
        .search(id(1), None, None)
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after } if retry_after == std::time::Duration::from_secs(7)
        ),
        "{err:?}"
    );
}

// ----- Success rule --------------------------------------------------------

#[tokio::test]
async fn a_304_is_a_redirect_without_a_location() {
    let err = custom_format_schema_answering(ResponseTemplate::new(304))
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::Redirected {
                status: 304,
                location: None
            }
        ),
        "{err:?}"
    );
}

/// The error from `GET /api/v3/system/task` against a server answering
/// `response`.
#[expect(
    clippy::unwrap_used,
    reason = "every response the tests pass is an error status"
)]
async fn system_task_answering(response: ResponseTemplate) -> Error {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/system/task"))
        .respond_with(response)
        .expect(1)
        .mount(&server)
        .await;
    client_for_url(&server.uri())
        .request(Method::GET, ["api", "v3", "system", "task"])
        .send::<serde_json::Value>()
        .await
        .unwrap_err()
}

#[tokio::test]
async fn a_redirect_is_not_followed_so_the_api_key_never_reaches_its_target() {
    let target = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_string("[]"))
        .mount(&target)
        .await;

    let err = system_task_answering(
        ResponseTemplate::new(302)
            .insert_header("Location", format!("{}/api/v3/system/task", target.uri())),
    )
    .await;

    assert!(
        matches!(
            &err,
            Error::Redirected { status: 302, location: Some(origin) } if *origin == target.uri()
        ),
        "{err:?}"
    );
    assert!(received(&target).await.is_empty());
    assert!(!err.is_not_found());
}

#[tokio::test]
async fn a_redirect_without_a_location_has_no_location() {
    let err = system_task_answering(ResponseTemplate::new(301)).await;
    assert!(
        matches!(
            err,
            Error::Redirected {
                status: 301,
                location: None
            }
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn a_redirect_keeps_only_the_origin_of_its_location() {
    let err = system_task_answering(
        ResponseTemplate::new(302)
            .insert_header("Location", "http://other.example:8443/x?apikey=SECRET"),
    )
    .await;

    assert!(
        matches!(
            &err,
            Error::Redirected { status: 302, location: Some(origin) }
                if origin == "http://other.example:8443"
        ),
        "{err:?}"
    );
    assert_eq!(
        err.to_string(),
        "server answered with a redirect (302) to http://other.example:8443; \
         set base_url to the final address"
    );
    assert!(!format!("{err:?}").contains("SECRET"));
    assert!(!err.to_string().contains("SECRET"));
    assert!(std::error::Error::source(&err).is_none());
}

#[tokio::test]
async fn another_non_success_status_is_an_api_error_with_the_raw_body() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/system/task"))
        .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
        .mount(&server)
        .await;
    let err = client_for_url(&server.uri())
        .request(Method::GET, ["api", "v3", "system", "task"])
        .send::<serde_json::Value>()
        .await
        .unwrap_err();
    assert!(
        matches!(&err, Error::Api(api) if api.status() == 500 && api.message() == "boom"),
        "{err:?}"
    );
    assert_eq!(err.to_string(), "API error (500): boom");
}

#[tokio::test]
async fn an_undecodable_success_body_is_a_deserialization_error() {
    let err = custom_format_schema_answering(ResponseTemplate::new(200).set_body_string("{"))
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Deserialization { .. }), "{err:?}");
}

// ----- Headers -------------------------------------------------------------

/// Asserts `request` carries `X-Api-Key` and `User-Agent` exactly once each,
/// with the configured key and the crate's user agent.
fn assert_auth_headers_once(request: &Request) {
    let at = request.url.path();
    let keys: Vec<_> = request.headers.get_all("x-api-key").iter().collect();
    assert_eq!(keys, [KEY], "{at}");
    let agents: Vec<_> = request.headers.get_all("user-agent").iter().collect();
    assert_eq!(
        agents,
        [concat!("sonarr-rs/", env!("CARGO_PKG_VERSION"))],
        "{at}"
    );
}

#[tokio::test]
async fn every_request_carries_the_api_key_and_user_agent_exactly_once() {
    let server = MockServer::start().await;
    Mock::given(path("/api"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .mount(&server)
        .await;
    Mock::given(path("/api/v3/command"))
        .respond_with(
            ResponseTemplate::new(201).set_body_json(serde_json::json!({"name": "RssSync"})),
        )
        .mount(&server)
        .await;
    Mock::given(path("/api/v3/system/status"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .mount(&server)
        .await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .mount(&server)
        .await;
    let client = client_for_url(&server.uri());

    client
        .request(Method::GET, ["api", "v3", "system", "task"])
        .send::<serde_json::Value>()
        .await
        .unwrap();
    client.system().api_info().await.unwrap();
    client
        .commands()
        .run(sonarr_core::requests::CommandRequest::new("RssSync", None).unwrap())
        .await
        .unwrap();
    client.custom_formats().schema().await.unwrap();
    // System methods also use the seam and the client's default headers.
    client.system().status().await.unwrap();

    let requests = received(&server).await;
    assert_eq!(requests.len(), 5);
    for request in &requests {
        assert_auth_headers_once(request);
    }
}

#[tokio::test]
async fn raw_v5_request_carries_the_api_key_and_user_agent_exactly_once() {
    let server = MockServer::start().await;
    Mock::given(path("/api/v5/system/task"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .expect(1)
        .mount(&server)
        .await;
    client_for_url(&server.uri())
        .request(Method::GET, ["api", "v5", "system", "task"])
        .send::<serde_json::Value>()
        .await
        .unwrap();

    let requests = received(&server).await;
    assert_eq!(requests.len(), 1);
    assert_auth_headers_once(&requests[0]);
}

#[tokio::test]
async fn a_caller_supplied_http_client_never_follows_a_redirect_with_the_key() {
    let target = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_string("[]"))
        .mount(&target)
        .await;
    let server = MockServer::start().await;
    Mock::given(path("/api/v3/system/task"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{}/api/v3/system/task", target.uri())),
        )
        .expect(1)
        .mount(&server)
        .await;
    let client = SonarrClient::builder()
        .base_url(server.uri().as_str())
        .api_key(SecretString::from(KEY))
        .http_client(reqwest::Client::builder())
        .build()
        .unwrap();

    let err = client
        .request(Method::GET, ["api", "v3", "system", "task"])
        .send::<serde_json::Value>()
        .await
        .unwrap_err();

    assert!(
        matches!(&err, Error::Redirected { status: 302, .. }),
        "{err:?}"
    );
    assert!(received(&target).await.is_empty());
    let requests = received(&server).await;
    assert_eq!(requests.len(), 1);
    assert_auth_headers_once(&requests[0]);
}

// ----- Server detection ----------------------------------------------------

/// A slow answer keeps the first detection in flight while the second call
/// arrives, which only a real server can delay.
#[tokio::test]
async fn server_info_coalesces_concurrent_first_calls_into_one_request() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("X-Application-Version", "4.0.18.2971")
                .set_body_json(serde_json::json!({"current": "v3", "deprecated": []}))
                .set_delay(std::time::Duration::from_millis(200)),
        )
        .expect(1)
        .mount(&server)
        .await;

    let client = client_for_url(&server.uri());
    let clone = client.clone();
    let (system, clone_system) = (client.system(), clone.system());
    let (first, second) = tokio::join!(system.server_info(), clone_system.server_info());
    assert_eq!(first.unwrap(), second.unwrap());
}

// ----- send_bytes ----------------------------------------------------------

#[tokio::test]
async fn send_bytes_returns_the_exact_binary_body() {
    let server = MockServer::start().await;
    let bytes = vec![0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x80, 0xff, 0xd9];
    Mock::given(method("GET"))
        .and(path("/api/v3/mediacover/12/poster.jpg"))
        .and(header("X-Api-Key", KEY))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_bytes(bytes.clone())
                .insert_header("Content-Type", "image/jpeg"),
        )
        .expect(1)
        .mount(&server)
        .await;

    let cover = client_for_url(&server.uri())
        .request(Method::GET, ["api", "v3", "mediacover", "12", "poster.jpg"])
        .send_bytes()
        .await
        .unwrap();
    assert_eq!(cover, bytes);
    assert_auth_headers_once(received(&server).await.first().unwrap());
}

#[tokio::test]
async fn send_bytes_returns_an_empty_vec_for_a_204() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/mediacover/12/poster.jpg"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    let cover = client_for_url(&server.uri())
        .request(Method::GET, ["api", "v3", "mediacover", "12", "poster.jpg"])
        .send_bytes()
        .await
        .unwrap();
    assert_eq!(cover, Vec::<u8>::new());
}

#[tokio::test]
async fn send_bytes_returns_a_404_with_the_raw_body() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/mediacover/12/poster.jpg"))
        .respond_with(ResponseTemplate::new(404).set_body_string("cover not found"))
        .expect(1)
        .mount(&server)
        .await;
    let err = client_for_url(&server.uri())
        .request(Method::GET, ["api", "v3", "mediacover", "12", "poster.jpg"])
        .send_bytes()
        .await
        .unwrap_err();
    assert!(
        matches!(&err, Error::Api(api) if api.status() == 404 && api.message() == "cover not found"),
        "{err:?}"
    );
}

#[tokio::test]
async fn send_bytes_reports_the_retry_after_header() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/mediacover/12/poster.jpg"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "7"))
        .expect(1)
        .mount(&server)
        .await;
    let err = client_for_url(&server.uri())
        .request(Method::GET, ["api", "v3", "mediacover", "12", "poster.jpg"])
        .send_bytes()
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after } if retry_after == std::time::Duration::from_secs(7)
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn send_bytes_percent_encodes_path_segments() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/mediacover/12/a%20b+c.jpg"))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;
    client_for_url(&server.uri())
        .request(Method::GET, ["api", "v3", "mediacover", "12", "a b+c.jpg"])
        .send_bytes()
        .await
        .unwrap();
    let requests = received(&server).await;
    let request = requests.first().unwrap();
    assert_eq!(request.url.path(), "/api/v3/mediacover/12/a%20b+c.jpg");
    assert_eq!(request.url.query(), None);
}

// ----- request -------------------------------------------------------------

#[tokio::test]
async fn request_sends_the_path_under_the_v3_base() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/system/task"))
        .and(header("X-Api-Key", KEY))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!([{"name": "RSS Sync"}])),
        )
        .expect(1)
        .mount(&server)
        .await;
    let tasks: serde_json::Value = client_for_url(&server.uri())
        .request(Method::GET, ["api", "v3", "system", "task"])
        .send()
        .await
        .unwrap();
    assert_eq!(tasks, serde_json::json!([{"name": "RSS Sync"}]));
}

#[tokio::test]
async fn request_segments_start_at_the_base_url() {
    let server = MockServer::start().await;
    Mock::given(path("/sonarr/api/v5/system/task"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .expect(1)
        .mount(&server)
        .await;
    client_for_url(&format!("{}/sonarr", server.uri()))
        .request(Method::GET, ["api", "v5", "system", "task"])
        .send::<serde_json::Value>()
        .await
        .unwrap();
}

#[tokio::test]
async fn request_decodes_an_empty_success_body_as_null() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200))
        .expect(2)
        .mount(&server)
        .await;
    let client = client_for_url(&server.uri());
    client
        .request(Method::DELETE, ["api", "v3", "blocklist", "7"])
        .send::<()>()
        .await
        .unwrap();
    let maybe: Option<serde_json::Value> = client
        .request(Method::GET, ["api", "v3", "blocklist", "7"])
        .send()
        .await
        .unwrap();
    assert_eq!(maybe, None);
}

#[tokio::test]
async fn request_sends_repeated_query_keys_repeated() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .mount(&server)
        .await;
    client_for_url(&server.uri())
        .request(Method::GET, ["api", "v3", "history"])
        .query(&[("seriesIds", "1"), ("seriesIds", "2"), ("sortKey", "a b")])
        .send::<serde_json::Value>()
        .await
        .unwrap();
    let requests = received(&server).await;
    let sent: Vec<(String, String)> = requests
        .first()
        .unwrap()
        .url
        .query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    assert_eq!(
        sent,
        [
            ("seriesIds".to_owned(), "1".to_owned()),
            ("seriesIds".to_owned(), "2".to_owned()),
            ("sortKey".to_owned(), "a b".to_owned()),
        ]
    );
}

#[tokio::test]
async fn request_percent_encodes_path_segments_rather_than_form_encoding_them() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .mount(&server)
        .await;
    client_for_url(&server.uri())
        .request(Method::GET, ["api", "v3", "tag", "a b+c"])
        .send::<serde_json::Value>()
        .await
        .unwrap();
    let requests = received(&server).await;
    let request = requests.first().unwrap();
    assert_eq!(request.url.path(), "/api/v3/tag/a%20b+c");
    assert_eq!(request.url.query(), None);
}

#[tokio::test]
async fn request_sends_a_json_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v3/tag"))
        .and(header("Content-Type", "application/json"))
        .and(body_json(serde_json::json!({"label": "hd"})))
        .respond_with(
            ResponseTemplate::new(201).set_body_json(serde_json::json!({"id": 3, "label": "hd"})),
        )
        .expect(1)
        .mount(&server)
        .await;
    let created: serde_json::Value = client_for_url(&server.uri())
        .request(Method::POST, ["api", "v3", "tag"])
        .json(&serde_json::json!({"label": "hd"}))
        .send()
        .await
        .unwrap();
    assert_eq!(created, serde_json::json!({"id": 3, "label": "hd"}));
}

#[tokio::test]
async fn paths_keep_the_base_url_path() {
    let server = MockServer::start().await;
    Mock::given(path("/sonarr/api"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/sonarr/api/v3/system/task"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .expect(1)
        .mount(&server)
        .await;
    let client = client_for_url(&format!("{}/sonarr/", server.uri()));
    client.system().api_info().await.unwrap();
    client
        .request(Method::GET, ["api", "v3", "system", "task"])
        .send::<serde_json::Value>()
        .await
        .unwrap();
}

// ----- Construction --------------------------------------------------------

#[test]
fn debug_output_never_contains_the_api_key() {
    let key = "k".repeat(32);
    let config = Config::new(
        "http://sonarr.test:8989".parse().unwrap(),
        SecretString::from(key.clone()),
    );
    let client = SonarrClient::from_config(&config).unwrap();
    let rendered = format!("{client:?}");
    assert!(!rendered.contains(&key), "{rendered}");
    let pretty = format!("{client:#?}");
    assert!(!pretty.contains(&key), "{pretty}");
}

#[test]
fn unusable_base_urls_fail_the_config_load() {
    for base_url in [
        "not a url",
        "mailto:sonarr@example.test",
        "ftp://sonarr.test",
        "http://user:pass@sonarr.test",
        "http://sonarr.test/?apikey=x",
        "http://sonarr.test/#top",
    ] {
        let overrides = ConfigOverrides {
            config_path: Some("/__sonarr_core_tests__/missing.toml".into()),
            base_url: Some(base_url.to_owned()),
            api_key: Some(SecretString::from(KEY)),
        };
        let err = Config::load_with_env(overrides, &MapEnv::new()).unwrap_err();
        assert!(
            matches!(err, Error::Config(ConfigError::InvalidBaseUrl { .. })),
            "{base_url}: {err:?}"
        );
    }
}

#[tokio::test]
async fn log_file_encodes_filename_as_a_path_segment() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        // Wiremock compares URL::path(), which retains percent encoding.
        .and(path("/api/v3/log/file/sonarr%20debug.txt"))
        .respond_with(ResponseTemplate::new(200).set_body_string("raw log text\n"))
        .expect(1)
        .mount(&server)
        .await;

    let mut text = Vec::new();
    client_for_url(&server.uri())
        .logs()
        .file("sonarr debug.txt")
        .write_to(&mut text)
        .await
        .unwrap();
    assert_eq!(text, b"raw log text\n");
}

// ----- Path segments ------------------------------------------------------

#[tokio::test]
async fn dot_and_empty_path_segments_are_refused_before_any_request() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .expect(0)
        .mount(&server)
        .await;
    let client = client_for_url(&server.uri());
    for bad in [
        ["api", "v3", "series", "..", "system"],
        ["api", "v3", "series", ".", "1"],
        ["api", "v3", "series", "", "1"],
        ["api", "v3", "series", "1", ""],
    ] {
        let err = client
            .request(Method::GET, bad)
            .send::<serde_json::Value>()
            .await
            .unwrap_err();
        assert!(
            matches!(&err, Error::InvalidInput { field, .. } if field == "path"),
            "{bad:?}: {err:?}"
        );
    }
    let err = client
        .logs()
        .file("..")
        .write_to(&mut Vec::new())
        .await
        .unwrap_err();
    assert!(
        matches!(&err, Error::InvalidInput { field, .. } if field == "path"),
        "{err:?}"
    );
}

// ----- Proxies -------------------------------------------------------------

/// The variable that hands the mock server's URL to the child process.
const PROXY_CHILD_MOCK_VAR: &str = "SONARR_TEST_PROXY_CHILD_MOCK";

#[tokio::test]
async fn a_loopback_base_url_bypasses_a_proxy_from_the_environment() {
    let server = MockServer::start().await;
    Mock::given(path("/api/v3/system/task"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .expect(1)
        .mount(&server)
        .await;
    let dead_port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let proxy = format!("http://127.0.0.1:{dead_port}");
    // The proxy variables are set in a child process so this test never
    // mutates the environment other tests in this process read.
    let uri = server.uri();
    run_alone(
        "transport::loopback_proxy_child",
        &[
            ("HTTP_PROXY", &proxy),
            ("http_proxy", &proxy),
            ("HTTPS_PROXY", &proxy),
            ("ALL_PROXY", &proxy),
            (PROXY_CHILD_MOCK_VAR, &uri),
        ],
    );
}

/// Runs only as the child of the proxy test above, which names the mock.
#[tokio::test]
#[ignore = "run by a_loopback_base_url_bypasses_a_proxy_from_the_environment"]
async fn loopback_proxy_child() {
    let Ok(mock) = std::env::var(PROXY_CHILD_MOCK_VAR) else {
        return;
    };
    client_for_url(&mock)
        .request(Method::GET, ["api", "v3", "system", "task"])
        .send::<serde_json::Value>()
        .await
        .unwrap();
}

// ----- Tracing -------------------------------------------------------------

#[expect(
    clippy::unwrap_used,
    reason = "writing to a String cannot fail and no capture lock is held across a panic"
)]
mod capture {
    use std::fmt::Write as _;
    use std::sync::{Arc, Mutex};

    use tracing::field::{Field, Visit};
    use tracing::span::{Attributes, Id};
    use tracing::{Event, Subscriber};
    use tracing_subscriber::layer::{Context, Layer};

    /// Every span and event seen, as `name: field=value ...` lines.
    #[derive(Clone, Default)]
    pub(crate) struct Captured {
        pub(crate) spans: Arc<Mutex<Vec<String>>>,
        pub(crate) events: Arc<Mutex<Vec<String>>>,
    }

    struct Line(String);

    impl Visit for Line {
        fn record_str(&mut self, field: &Field, value: &str) {
            write!(self.0, " {}={value}", field.name()).unwrap();
        }

        fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
            write!(self.0, " {}={value:?}", field.name()).unwrap();
        }
    }

    impl<S: Subscriber> Layer<S> for Captured {
        fn on_new_span(&self, attrs: &Attributes<'_>, _id: &Id, _ctx: Context<'_, S>) {
            let mut line = Line(format!("{}:", attrs.metadata().name()));
            attrs.record(&mut line);
            self.spans.lock().unwrap().push(line.0);
        }

        fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
            let mut line = Line(format!("{}:", event.metadata().level()));
            event.record(&mut line);
            self.events.lock().unwrap().push(line.0);
        }
    }
}

/// The variable that marks the tracing test's child process.
const SPAN_CHILD_VAR: &str = "SONARR_TEST_SPAN_CHILD";

// Callsite interest is cached process-wide, so a callsite another test
// thread registers first can stay disabled for this thread's scoped
// subscriber; a process running only this test has no other thread.
#[test]
fn each_request_has_one_span_and_one_event_without_query_or_key() {
    run_alone("transport::span_child", &[(SPAN_CHILD_VAR, "1")]);
}

/// Runs only as the child of the tracing test above.
#[tokio::test]
#[ignore = "run by each_request_has_one_span_and_one_event_without_query_or_key"]
async fn span_child() {
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;

    if std::env::var_os(SPAN_CHILD_VAR).is_none() {
        return;
    }

    let server = MockServer::start().await;
    Mock::given(path("/api/v3/system/task"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .expect(1)
        .mount(&server)
        .await;
    let captured = capture::Captured::default();
    let _guard = tracing_subscriber::registry()
        .with(captured.clone())
        .set_default();

    client_for_url(&server.uri())
        .request(Method::GET, ["api", "v3", "system", "task"])
        .query(&[("apikey", "query-secret")])
        .send::<serde_json::Value>()
        .await
        .unwrap();

    let spans = captured.spans.lock().unwrap().clone();
    let events = captured.events.lock().unwrap().clone();
    let with_route: Vec<_> = spans
        .iter()
        .filter(|span| span.contains("route="))
        .collect();
    assert_eq!(with_route.len(), 1, "{spans:?}");
    assert!(with_route[0].contains("method=GET"), "{spans:?}");
    assert!(with_route[0].contains("route=GET /{path}"), "{spans:?}");
    let with_status: Vec<_> = events
        .iter()
        .filter(|event| event.contains("status="))
        .collect();
    assert_eq!(with_status.len(), 1, "{events:?}");
    assert!(with_status[0].contains("status=200"), "{events:?}");
    assert!(with_status[0].contains("elapsed_ms="), "{events:?}");
    let everything = format!("{spans:?}{events:?}");
    for secret in ["apikey", "query-secret", KEY, "system/task"] {
        assert!(!everything.contains(secret), "{secret} in {everything}");
    }
}

// ----- Downloads -----------------------------------------------------------

#[tokio::test]
async fn a_large_download_arrives_byte_for_byte() {
    let server = MockServer::start().await;
    let body: Vec<u8> = (0..5 * 1024 * 1024_u32)
        .map(|i| u8::try_from(i % 251).unwrap())
        .collect();
    Mock::given(path("/api/v3/mediacover/12/fanart.jpg"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(body.clone()))
        .expect(1)
        .mount(&server)
        .await;
    let downloaded = client_for_url(&server.uri())
        .request(Method::GET, ["api", "v3", "mediacover", "12", "fanart.jpg"])
        .send_bytes()
        .await
        .unwrap();
    assert_eq!(downloaded.len(), body.len());
    assert!(downloaded == body, "the downloaded bytes differ");
}

/// Sends `request` to a server that answers after an hour, waits until the
/// server has it, then pauses Tokio's clock so the client's time limit fires
/// at once. Returns the error and the virtual time the request waited.
#[expect(
    clippy::unwrap_used,
    reason = "the stalled server never answers, so the request always times out"
)]
async fn stalled<F, T>(request: impl FnOnce(SonarrClient) -> F) -> (Error, std::time::Duration)
where
    F: Future<Output = Result<T, Error>> + Send + 'static,
    T: std::fmt::Debug + Send + 'static,
{
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_delay(std::time::Duration::from_hours(1)))
        .mount(&server)
        .await;
    let started = tokio::time::Instant::now();
    let task = tokio::spawn(request(client_for_url(&server.uri())));
    while received(&server).await.is_empty() {
        tokio::task::yield_now().await;
    }
    tokio::time::pause();
    let outcome = task.await.unwrap();
    let waited = started.elapsed();
    (outcome.unwrap_err(), waited)
}

#[tokio::test]
async fn the_transfer_timeout_not_the_request_timeout_governs_a_download() {
    let (error, waited) = stalled(|client| async move {
        client
            .request(Method::GET, ["api", "v3", "mediacover", "12", "fanart.jpg"])
            .send_bytes()
            .await
    })
    .await;
    assert!(
        matches!(
            error,
            Error::Timeout {
                kind: sonarr_core::error::TimeoutKind::Transfer
            }
        ),
        "{error:?}"
    );
    assert!(waited >= std::time::Duration::from_secs(300), "{waited:?}");
}

#[tokio::test]
async fn the_request_timeout_governs_a_json_request() {
    let (error, waited) = stalled(|client| async move {
        client
            .request(Method::GET, ["api", "v3", "system", "task"])
            .send::<serde_json::Value>()
            .await
    })
    .await;
    assert!(
        matches!(
            error,
            Error::Timeout {
                kind: sonarr_core::error::TimeoutKind::Request
            }
        ),
        "{error:?}"
    );
    assert!(waited >= std::time::Duration::from_secs(30), "{waited:?}");
    assert!(waited < std::time::Duration::from_secs(300), "{waited:?}");
}

// ----- Status, decoding and error bodies --------------------------------

#[tokio::test]
async fn a_decode_failure_names_the_route_and_its_position_but_no_response_text() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(
            ResponseTemplate::new(200).set_body_string(r#"{"id": 5, "title": ["sentinel-body"]}"#),
        )
        .expect(1)
        .mount(&server)
        .await;
    let error = client_for_url(&server.uri())
        .series()
        .get(id(5))
        .await
        .unwrap_err();
    let Error::Deserialization { endpoint, source } = &error else {
        panic!("expected Error::Deserialization, got {error:?}");
    };
    assert_eq!(*endpoint, "GET /api/v3/series/{id}");
    assert_eq!((source.line(), source.column()), (1, 19));
    for rendered in [
        error.to_string(),
        format!("{error:?}"),
        format!("{:#}", anyhow::Error::from(error)),
    ] {
        assert!(!rendered.contains("sentinel"), "{rendered}");
        assert!(!rendered.contains("title"), "{rendered}");
    }
}

#[tokio::test]
async fn a_syntax_error_in_a_success_body_is_a_deserialization_error() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_string("{\nsentinel-body"))
        .expect(1)
        .mount(&server)
        .await;
    let error = client_for_url(&server.uri())
        .request(Method::GET, ["api", "v3", "series", "5"])
        .send::<serde_json::Value>()
        .await
        .unwrap_err();
    let Error::Deserialization { source, .. } = &error else {
        panic!("expected Error::Deserialization, got {error:?}");
    };
    assert_eq!((source.line(), source.column()), (2, 1));
    let chain = format!("{:#}", anyhow::Error::from(error));
    assert!(!chain.contains("sentinel"), "{chain}");
}

#[expect(
    clippy::unwrap_used,
    reason = "every status the tests pass is an error status"
)]
async fn status_error(status: u16) -> Error {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(status).set_body_string("server body"))
        .expect(1)
        .mount(&server)
        .await;
    client_for_url(&server.uri())
        .system()
        .status()
        .await
        .unwrap_err()
}

#[tokio::test]
async fn a_401_is_an_authentication_error() {
    let error = status_error(401).await;
    assert!(matches!(error, Error::Authentication), "{error:?}");
    assert!(!error.outcome_unknown());
}

#[tokio::test]
async fn a_403_is_a_forbidden_error() {
    let error = status_error(403).await;
    assert!(matches!(error, Error::Forbidden), "{error:?}");
}

#[tokio::test]
async fn a_refused_connection_names_its_cause_without_the_url() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let base_url = format!("http://{address}/sonarr-path-marker");
    let error = SonarrClient::from_config(&Config::new(
        base_url.clone().parse().unwrap(),
        SecretString::from("test-key".to_owned()),
    ))
    .unwrap()
    .system()
    .status()
    .await
    .unwrap_err();
    assert!(matches!(error, Error::Http(_)), "{error:?}");
    assert!(!error.outcome_unknown());
    let public = error.public_message();
    assert!(public.contains("connection refused"), "{public}");
    assert!(!public.contains(&address.port().to_string()), "{public}");
    for rendered in [
        public.into_owned(),
        format!("{error:?}"),
        format!("{:#}", anyhow::Error::from(error)),
    ] {
        assert!(!rendered.contains("sonarr-path-marker"), "{rendered}");
        assert!(!rendered.contains("http://"), "{rendered}");
    }
}

const ERROR_BODY_CAP: usize = 8192;
const TRUNCATION_MARKER: &str = "… (truncated)";

#[expect(
    clippy::unwrap_used,
    reason = "the mock server URI is a valid base URL and every status passed is an error"
)]
async fn api_error_for(status: u16, body: Vec<u8>, api_key: &str) -> Error {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(status).set_body_raw(body, "text/plain"))
        .expect(1)
        .mount(&server)
        .await;
    SonarrClient::from_config(&Config::new(
        server.uri().parse().unwrap(),
        SecretString::from(api_key.to_owned()),
    ))
    .unwrap()
    .request(Method::GET, ["api", "v3", "system", "status"])
    .send::<serde_json::Value>()
    .await
    .unwrap_err()
}

#[tokio::test]
async fn oversized_error_body_is_capped_and_marked_truncated() {
    let error = api_error_for(500, vec![b'x'; 1024 * 1024], "test-key").await;
    let Error::Api(api) = error else {
        panic!("expected Error::Api, got {error:?}");
    };
    let (status, message) = (api.status(), api.message().to_owned());
    assert_eq!(status, 500);
    assert!(message.ends_with(TRUNCATION_MARKER), "{}", message.len());
    assert!(message.len() <= ERROR_BODY_CAP + TRUNCATION_MARKER.len());
}

#[tokio::test]
async fn an_error_body_of_exactly_the_cap_is_kept_whole_and_unmarked() {
    let error = api_error_for(500, vec![b'x'; ERROR_BODY_CAP], "test-key").await;
    let Error::Api(api) = error else {
        panic!("expected Error::Api, got {error:?}");
    };
    assert_eq!(api.message(), "x".repeat(ERROR_BODY_CAP));
}

/// Serves one `500` whose header promises more body than it sends: it sends
/// `sent` bytes, then holds the connection open without sending the rest.
#[expect(
    clippy::unwrap_used,
    reason = "a loopback listener binds, and the one test client connects and reads"
)]
fn stalling_error_server(sent: usize) -> std::net::SocketAddr {
    use std::io::{Read, Write};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut byte = [0_u8; 1];
        while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap() == 1 {
            request.push(byte[0]);
        }
        let head = format!(
            "HTTP/1.1 500 Internal Server Error\r\ncontent-type: text/plain\r\ncontent-length: {}\r\n\r\n",
            sent.saturating_add(1024)
        );
        stream.write_all(head.as_bytes()).unwrap();
        stream.write_all(&vec![b'x'; sent]).unwrap();
        stream.flush().unwrap();
        std::thread::sleep(std::time::Duration::from_secs(10));
    });
    address
}

#[tokio::test]
async fn an_error_body_stops_being_read_once_past_the_cap() {
    let api_key = "test-key";
    // The cap leaves room for a key straddling the cut, plus one byte to
    // tell an oversized body from one that fits.
    let address = stalling_error_server(ERROR_BODY_CAP + api_key.len() + 1);
    let error = SonarrClient::builder()
        .base_url(format!("http://{address}").as_str())
        .api_key(SecretString::from(api_key))
        .timeout(std::time::Duration::from_secs(3))
        .build()
        .unwrap()
        .request(Method::GET, ["api", "v3", "system", "status"])
        .send::<serde_json::Value>()
        .await
        .unwrap_err();
    let Error::Api(api) = error else {
        panic!("expected Error::Api, got {error:?}");
    };
    assert!(api.message().ends_with(TRUNCATION_MARKER), "{api:?}");
}

#[tokio::test]
async fn truncated_multibyte_body_stays_valid_utf8() {
    // One leading byte puts every 3-byte character off the cap's alignment,
    // so the cut falls inside a character.
    let body = format!("x{}", "€".repeat(ERROR_BODY_CAP));
    let error = api_error_for(500, body.into_bytes(), "test-key").await;
    let Error::Api(api) = error else {
        panic!("expected Error::Api, got {error:?}");
    };
    let kept = api.message().strip_suffix(TRUNCATION_MARKER).unwrap();
    assert!(kept.len() <= ERROR_BODY_CAP);
    assert!(kept.len() > ERROR_BODY_CAP - 3);
    assert!(kept.strip_prefix('x').unwrap().chars().all(|c| c == '€'));
}

#[tokio::test]
async fn error_body_secrets_are_redacted_from_display_and_debug() {
    let api_key = "0123456789abcdef0123456789abcdef";
    let body = format!(
        "request failed: {api_key} GET /api/v3/series?apikey=SECRET&page=1 \
         {{\"password\":\"SECRET\"}} {{\"apiKey\": \"SECRET\"}}"
    );
    let error = api_error_for(400, body.into_bytes(), api_key).await;
    assert!(
        matches!(error, Error::Api(ref api) if api.status() == 400),
        "{error:?}"
    );
    for rendered in [error.to_string(), format!("{error:?}")] {
        assert!(!rendered.contains("SECRET"), "{rendered}");
        assert!(!rendered.contains(api_key), "{rendered}");
        assert!(rendered.contains("page=1"), "{rendered}");
    }
}

/// Returns the byte offset of the first occurrence of `needle` in `haystack`.
fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Splits `haystack` on every non-overlapping occurrence of `needle`.
#[expect(clippy::unwrap_used, reason = "split always yields at least one part")]
fn split_bytes<'a>(haystack: &'a [u8], needle: &[u8]) -> Vec<&'a [u8]> {
    let mut pieces = Vec::new();
    let mut rest = haystack;
    while let Some(at) = find_bytes(rest, needle) {
        let (head, tail) = rest.split_at(at);
        pieces.push(head);
        rest = tail.strip_prefix(needle).unwrap();
    }
    pieces.push(rest);
    pieces
}

#[tokio::test]
async fn an_upload_is_exactly_one_multipart_part_with_its_name_and_mime() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v3/system/backup/restore/upload"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"restartRequired": true})),
        )
        .expect(1)
        .mount(&server)
        .await;

    let archive = b"PK\x03\x04probe-archive\x00\xff\r\nend".to_vec();
    client_for_url(&server.uri())
        .backups()
        .upload_restore(std::io::Cursor::new(archive.clone()), "probe backup.zip")
        .await
        .unwrap();

    let requests = received(&server).await;
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    let body_text = String::from_utf8_lossy(&request.body).into_owned();
    let content_type = request
        .headers
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap();
    let boundary = content_type
        .strip_prefix("multipart/form-data; boundary=")
        .unwrap_or_else(|| panic!("content-type: {content_type}"));

    // Splitting on the delimiter yields: the empty preamble, one segment per
    // part, then the close delimiter's trailing "--\r\n". Exactly one part
    // means exactly three segments.
    let delimiter = format!("--{boundary}");
    let segments = split_bytes(&request.body, delimiter.as_bytes());
    assert_eq!(segments.len(), 3, "body: {body_text}");
    assert!(segments[0].is_empty(), "body: {body_text}");
    assert_eq!(segments[2], b"--\r\n", "body: {body_text}");

    let part = segments[1]
        .strip_prefix(b"\r\n")
        .unwrap_or_else(|| panic!("body: {body_text}"));
    let header_end = find_bytes(part, b"\r\n\r\n").unwrap_or_else(|| panic!("body: {body_text}"));
    let (headers, after_headers) = part.split_at(header_end);
    let headers = std::str::from_utf8(headers).unwrap();
    let content = after_headers
        .strip_prefix(b"\r\n\r\n")
        .and_then(|rest| rest.strip_suffix(b"\r\n"))
        .unwrap_or_else(|| panic!("body: {body_text}"));

    let header_lines: Vec<&str> = headers.split("\r\n").collect();
    assert_eq!(
        header_lines,
        [
            r#"Content-Disposition: form-data; name="restore"; filename="probe backup.zip""#,
            "Content-Type: application/octet-stream",
        ],
        "body: {body_text}"
    );
    assert_eq!(content, archive.as_slice(), "body: {body_text}");
}
