//! Offline tests for [`SonarrClient`](sonarr_core::SonarrClient) endpoints,
//! answered by an in-memory transport.

use serde_json::{Value, json};
use sonarr_core::client::providers::{
    DownloadClient, Indexer, Notification, ProviderTestAllResult, ProviderValidationFailure,
};
use sonarr_core::client::{ReleaseSearch, settings};
use sonarr_core::models;
use sonarr_core::requests::{Ids, Paging, SeriesBulkDelete, SeriesBulkEdit, SeriesEdits, TagEdit};
use sonarr_core::testing::{Canned, InMemory, Recorded, RecordedBody};
use sonarr_core::{Error, Method};

use crate::common::{client_for, fixture, id, ids, memory, off_schema_memory, only_request};

/// A `status` response with no body.
fn empty(status: u16) -> Canned {
    Canned::text(status, "")
}

/// Every request `memory` recorded, as `METHOD path`.
fn sent(memory: &InMemory) -> Vec<String> {
    memory
        .requests()
        .iter()
        .map(|request| format!("{} {}", request.method, request.path))
        .collect()
}

/// The first value of the query parameter `key`, if `request` sent one.
fn query<'a>(request: &'a Recorded, key: &str) -> Option<&'a str> {
    request
        .query
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
}

/// The JSON body `request` sent.
#[expect(
    clippy::panic,
    reason = "a request without a JSON body fails the test that expected one"
)]
fn json_body(request: &Recorded) -> &Value {
    match &request.body {
        RecordedBody::Json(body) => body,
        other @ (RecordedBody::None | RecordedBody::Multipart { .. }) => {
            panic!("expected a JSON body, got {other:?}")
        }
    }
}

#[tokio::test]
async fn system_status_parses() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/system/status",
        200,
        fixture("v3", "system_status"),
    );

    let status = client_for(&memory).system().status().await.unwrap();
    assert_eq!(status.app_name, Some("Sonarr".to_string()));
    assert_eq!(status.version, Some("4.0.0".to_string()));
    assert_eq!(only_request(&memory).path, "/api/v3/system/status");
}

#[tokio::test]
async fn system_status_parses_unknown_enum_value() {
    let memory = off_schema_memory();
    memory.respond(
        Method::GET,
        "/api/v3/system/status",
        200,
        json!({
            "appName": "Sonarr",
            "version": "5.0.0",
            "authentication": "someFutureAuth"
        }),
    );
    let status = client_for(&memory).system().status().await.unwrap();
    assert!(matches!(
        status.authentication,
        Some(models::AuthenticationType::Other(ref raw)) if raw == "someFutureAuth"
    ));
}

#[tokio::test]
async fn system_status_parses_oidc_authentication() {
    let memory = memory();
    let mut answer = fixture("v3", "system_status");
    answer["version"] = "5.0.0".into();
    answer["authentication"] = "oidc".into();
    memory.respond(Method::GET, "/api/v3/system/status", 200, answer);
    let status = client_for(&memory).system().status().await.unwrap();
    assert_eq!(
        status.authentication,
        Some(models::AuthenticationType::Oidc)
    );
}

#[tokio::test]
async fn host_config_parses_oidc_and_localhost_bypass() {
    let memory = memory();
    let mut host = fixture("v3", "host_config");
    host["authenticationMethod"] = "oidc".into();
    host["authenticationRequired"] = "disabledForLocalhost".into();
    memory.respond(Method::GET, "/{path}", 200, host);
    let client = client_for(&memory);
    let cfg: models::HostConfigResource = client
        .request(Method::GET, ["api", "v3", "config", "host"])
        .send()
        .await
        .unwrap();
    assert_eq!(
        cfg.authentication_method,
        Some(models::AuthenticationType::Oidc)
    );
    assert_eq!(
        cfg.authentication_required,
        Some(models::AuthenticationRequiredType::DisabledForLocalhost)
    );
    assert_eq!(only_request(&memory).path, "/api/v3/config/host");
}

#[tokio::test]
async fn unknown_enum_value_round_trips_through_host_config_set() {
    let memory = memory();
    let mut host = fixture("v3", "host_config");
    host["proxyEnabled"] = true.into();
    host["proxyType"] = "someFutureProxy".into();
    host["proxyHostname"] = "proxy.local".into();
    host["proxyPort"] = 8080.into();
    memory.respond(Method::GET, "/{path}", 200, host);
    memory.respond(
        Method::PUT,
        "/{path}",
        200,
        json!({
            "id": 1,
            "proxyType": "someFutureProxy"
        }),
    );
    let client = client_for(&memory);
    let cfg: models::HostConfigResource = client
        .request(Method::GET, ["api", "v3", "config", "host"])
        .send()
        .await
        .unwrap();
    assert_eq!(
        cfg.proxy_type,
        Some(models::ProxyType::Other("someFutureProxy".to_string()))
    );
    let updated: models::HostConfigResource = client
        .request(Method::PUT, ["api", "v3", "config", "host", "1"])
        .json(&cfg)
        .send()
        .await
        .unwrap();
    assert_eq!(
        updated.proxy_type,
        Some(models::ProxyType::Other("someFutureProxy".to_string()))
    );
    assert_eq!(
        sent(&memory),
        ["GET /api/v3/config/host", "PUT /api/v3/config/host/1"]
    );
    let put = &memory.requests()[1];
    assert_eq!(json_body(put)["proxyType"], json!("someFutureProxy"));
}

#[tokio::test]
async fn series_list_parses_collection() {
    let memory = memory();
    let the_wire = fixture("v3", "series");
    let mut breaking_bad = fixture("v3", "series");
    breaking_bad["id"] = 2.into();
    breaking_bad["title"] = "Breaking Bad".into();
    breaking_bad["tvdbId"] = 81189.into();
    memory.respond(
        Method::GET,
        "/api/v3/series",
        200,
        json!([the_wire, breaking_bad]),
    );

    let series = client_for(&memory).series().list(None, None).await.unwrap();
    assert_eq!(series.len(), 2);
    assert_eq!(series[0].title, Some("The Wire".to_string()));
    assert_eq!(series[1].tvdb_id, Some(81189));
}

#[tokio::test]
async fn a_series_range_is_that_slice_of_the_list_and_the_total() {
    let library: Vec<Value> = (1..=5)
        .map(|id| {
            let mut series = fixture("v3", "series");
            series["id"] = id.into();
            series
        })
        .collect();
    let memory = memory();
    let client = client_for(&memory);
    memory.respond(Method::GET, "/api/v3/series", 200, json!(library));
    let all = client.series().list(None, None).await.unwrap();
    for (start, end, kept) in [
        (0, 2, 0..2),
        (2, 4, 2..4),
        (4, 6, 4..5),
        (5, 7, 0..0),
        (0, usize::MAX, 0..5),
        (usize::MAX, usize::MAX, 0..0),
        (2, 2, 0..0),
        (3, 1, 0..0),
    ] {
        memory.respond(Method::GET, "/api/v3/series", 200, json!(library));
        let range = client
            .series()
            .list_range(None, None, start..end)
            .await
            .unwrap();
        assert_eq!(range.records, all[kept], "{start}..{end}");
        assert_eq!(range.total_records, 5, "{start}..{end}");
    }
}

#[tokio::test]
async fn a_series_range_decodes_only_the_series_inside_it() {
    let memory = memory();
    let client = client_for(&memory);
    let library = json!([{"id": 1}, {"id": 2, "title": ["not text"]}, {"id": 3}]);
    for outside in [0..1, 2..3] {
        memory.respond(Method::GET, "/api/v3/series", 200, library.clone());
        let range = client
            .series()
            .list_range(None, None, outside)
            .await
            .unwrap();
        assert_eq!((range.records.len(), range.total_records), (1, 3));
    }
    memory.respond(Method::GET, "/api/v3/series", 200, library);
    let error = client
        .series()
        .list_range(None, None, 1..2)
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            Error::Deserialization {
                endpoint: "GET /api/v3/series",
                ..
            }
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_series_range_refuses_a_body_that_is_not_one_json_list() {
    let memory = memory();
    let client = client_for(&memory);
    for body in [
        r#"[{"id": 1}, {"id": 2"#,
        r#"[{"id": 1}, {"id": }, {"id": 3}]"#,
        r#"[{"id": 1}] trailing"#,
        r#"{"id": 1}"#,
        "",
    ] {
        for (start, end) in [(0, 1), (1, 2), (2, 3), (9, 10)] {
            memory.respond_with(Method::GET, "/api/v3/series", Canned::text(200, body));
            let error = client
                .series()
                .list_range(None, None, start..end)
                .await
                .unwrap_err();
            assert!(
                matches!(error, Error::Deserialization { .. }),
                "{start}..{end} of {body}: {error:?}"
            );
        }
    }
}

#[tokio::test]
async fn rate_limited_maps_to_rate_limited_error() {
    let memory = memory();
    memory.respond_with(Method::GET, "/api/v3/series/{id}", empty(429));

    let err = client_for(&memory).series().get(id(9)).await.unwrap_err();
    assert!(matches!(err, Error::RateLimited { .. }));
    assert_eq!(only_request(&memory).path, "/api/v3/series/9");
}

#[tokio::test]
async fn api_error_body_is_surfaced() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/series/{id}",
        404,
        json!({"message": "not found"}),
    );

    let err = client_for(&memory).series().get(id(9)).await.unwrap_err();
    assert_eq!(err.to_string(), "Series 9 not found.");
    assert!(matches!(err, Error::NotFound { kind: "Series", ref id } if id == "9"));
}

#[tokio::test]
async fn queue_sends_paging_and_parses() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/queue",
        200,
        fixture("v3", "queue_page"),
    );

    let paging = Paging {
        page: Some(2),
        page_size: Some(10),
        ..Default::default()
    };
    let queue = client_for(&memory)
        .queue()
        .list(paging, sonarr_core::client::QueueQuery::default())
        .await
        .unwrap();
    assert_eq!(queue.total_records, Some(1));
    let records = queue.records.unwrap_or_default();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].title, Some("S01E01".to_string()));
    let request = only_request(&memory);
    assert_eq!(query(&request, "page"), Some("2"));
    assert_eq!(query(&request, "pageSize"), Some("10"));
}

#[tokio::test]
async fn history_parses_null_and_non_string_data_values() {
    // Sonarr sends `data` maps with null and non-string values despite the spec
    // declaring `HashMap<String, String>`; a strict string map crashes parsing.
    let memory = off_schema_memory();
    memory.respond(
        Method::GET,
        "/api/v3/history",
        200,
        json!({
            "page": 1,
            "pageSize": 20,
            "totalRecords": 1,
            "records": [{
                "id": 7,
                "eventType": "grabbed",
                "data": {"imdbId": null, "age": 3, "indexer": "example"}
            }]
        }),
    );

    let history = client_for(&memory)
        .history()
        .list(
            Paging::default(),
            sonarr_core::client::HistoryQuery::default(),
        )
        .await
        .unwrap();
    let records = history.records.unwrap_or_default();
    assert_eq!(records.len(), 1);
    let data = records[0].data.clone().unwrap();
    assert_eq!(data["imdbId"], Value::Null);
    assert_eq!(data["age"], json!(3));
    assert_eq!(data["indexer"], json!("example"));
}

#[tokio::test]
async fn calendar_sends_rfc3339_bounds_and_parses_datetimes() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/calendar",
        200,
        fixture("v3", "calendar"),
    );

    let start = "2026-06-24T00:00:00Z".parse::<jiff::Timestamp>().unwrap();
    let end = "2026-07-01T00:00:00Z".parse::<jiff::Timestamp>().unwrap();
    let episodes = client_for(&memory)
        .calendar()
        .list(sonarr_core::client::CalendarQuery {
            start: Some(start),
            end: Some(end),
            unmonitored: Some(false),
            ..sonarr_core::client::CalendarQuery::default()
        })
        .await
        .unwrap();
    // The bounds must reach the wire as RFC 3339 with a numeric `+00:00` offset.
    let request = only_request(&memory);
    assert_eq!(query(&request, "start"), Some("2026-06-24T00:00:00+00:00"));
    assert_eq!(query(&request, "end"), Some("2026-07-01T00:00:00+00:00"));
    assert_eq!(episodes.len(), 1);
    assert_eq!(episodes[0].title, Some("Pilot".to_string()));
    // RFC 3339 timestamps parse into timestamps...
    let air = episodes[0].air_date_utc.unwrap();
    assert_eq!(
        air,
        "2026-06-25T01:00:00Z".parse::<jiff::Timestamp>().unwrap()
    );
    // ...and an explicit JSON null reads as absent.
    assert_eq!(episodes[0].grab_date, None);
}

#[tokio::test]
async fn queue_remove_sends_query_flags() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/queue/{id}", empty(200));

    client_for(&memory)
        .queue()
        .delete(
            id(5),
            sonarr_core::client::QueueRemoval {
                remove_from_client: Some(models::RemoveFromClient::Yes),
                blocklist: models::Blocklist::Yes,
                skip_redownload: models::SkipRedownload::No,
                change_category: None,
            },
        )
        .await
        .unwrap();
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/queue/5");
    assert_eq!(query(&request, "removeFromClient"), Some("true"));
    assert_eq!(query(&request, "blocklist"), Some("true"));
}

#[tokio::test]
async fn queue_remove_bulk_sends_ids_and_flags() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/queue/bulk", empty(200));

    client_for(&memory)
        .queue()
        .bulk_delete(
            ids([11, 22]),
            sonarr_core::client::QueueRemoval {
                remove_from_client: Some(models::RemoveFromClient::Yes),
                blocklist: models::Blocklist::No,
                skip_redownload: models::SkipRedownload::No,
                change_category: None,
            },
        )
        .await
        .unwrap();
    let request = only_request(&memory);
    assert_eq!(query(&request, "removeFromClient"), Some("true"));
    assert_eq!(query(&request, "blocklist"), Some("false"));
    assert_eq!(json_body(&request)["ids"], json!([11, 22]));
}

#[tokio::test]
async fn queue_grab_bulk_posts_ids() {
    let memory = memory();
    memory.respond_with(Method::POST, "/api/v3/queue/grab/bulk", empty(200));

    client_for(&memory)
        .queue()
        .bulk_grab(ids([3, 4, 5]))
        .await
        .unwrap();
    assert_eq!(json_body(&only_request(&memory))["ids"], json!([3, 4, 5]));
}

#[tokio::test]
async fn queue_grab_posts_to_the_id_path() {
    let memory = memory();
    memory.respond_with(Method::POST, "/api/v3/queue/grab/{id}", empty(200));

    assert!(matches!(
        client_for(&memory).queue().grab(id(42)).await,
        Ok(())
    ));
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/queue/grab/42");
    assert_eq!(request.body, RecordedBody::None);
}

#[tokio::test]
async fn history_retry_posts_to_the_failed_id_path() {
    let memory = memory();
    memory.respond_with(Method::POST, "/api/v3/history/failed/{id}", empty(200));

    assert!(matches!(
        client_for(&memory).history().retry(id(42)).await,
        Ok(())
    ));
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/history/failed/42");
    assert_eq!(request.body, RecordedBody::None);
}

#[tokio::test]
async fn blocklist_remove_deletes_the_id_path() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/blocklist/{id}", empty(200));

    assert!(matches!(
        client_for(&memory).blocklist().delete(id(42)).await,
        Ok(())
    ));
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/blocklist/42");
    assert_eq!(request.body, RecordedBody::None);
}

#[tokio::test]
async fn blocklist_clear_fetches_then_bulk_deletes() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/blocklist",
        200,
        fixture("v3", "blocklist_page"),
    );
    memory.respond_with(Method::DELETE, "/api/v3/blocklist/bulk", empty(200));

    let cleared = client_for(&memory).blocklist().clear().await.unwrap();
    assert_eq!(cleared, 2);
    assert_eq!(
        sent(&memory),
        ["GET /api/v3/blocklist", "DELETE /api/v3/blocklist/bulk"]
    );
    assert_eq!(
        memory.requests()[1].body,
        RecordedBody::Json(json!({"ids": [11, 22]}))
    );
}

#[tokio::test]
async fn blocklist_clear_stops_at_a_full_page_holding_every_reported_record() {
    let memory = memory();
    let full_page: Vec<Value> = (1..=250).map(|i| json!({"id": i})).collect();
    memory.respond(
        Method::GET,
        "/api/v3/blocklist",
        200,
        json!({"page": 1, "pageSize": 250, "totalRecords": 250, "records": full_page}),
    );
    memory.respond_with(Method::DELETE, "/api/v3/blocklist/bulk", empty(200));

    let cleared = client_for(&memory).blocklist().clear().await.unwrap();
    assert_eq!(cleared, 250);
    assert_eq!(
        sent(&memory),
        ["GET /api/v3/blocklist", "DELETE /api/v3/blocklist/bulk"]
    );
    assert_eq!(query(&memory.requests()[0], "pageSize"), Some("250"));
}

#[tokio::test]
async fn series_lookup_returns_every_match_and_sends_the_term() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/series/lookup",
        200,
        json!([{"title": "The Expanse", "tvdbId": 280_619}, {"title": "Expanse Origins"}]),
    );

    let found = client_for(&memory)
        .series()
        .lookup("expanse")
        .await
        .unwrap();
    let titles: Vec<_> = found.iter().map(|series| series.title.as_deref()).collect();
    assert_eq!(titles, [Some("The Expanse"), Some("Expanse Origins")]);
    assert_eq!(query(&only_request(&memory), "term"), Some("expanse"));
}

#[tokio::test]
async fn series_add_posts_the_lookup_with_its_options_and_returns_the_added_series() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/series",
        201,
        json!({"id": 9, "title": "The Expanse"}),
    );
    let lookup: models::SeriesResource =
        serde_json::from_value(json!({"title": "The Expanse", "tvdbId": 280_619})).unwrap();
    let add =
        sonarr_core::requests::SeriesAdd::from_lookup(lookup, id(4), "/tv".to_owned(), None, true);

    let added = client_for(&memory).series().add(add).await.unwrap();
    assert_eq!(added.id, Some(id(9)));
    let RecordedBody::Json(body) = only_request(&memory).body else {
        panic!("expected a JSON body");
    };
    assert_eq!(body["title"], "The Expanse");
    assert_eq!(body["qualityProfileId"], 4);
    assert_eq!(body["rootFolderPath"], "/tv");
}

#[tokio::test]
async fn generic_handles_debug_as_their_resource_and_client() {
    let memory = memory();
    let client = client_for(&memory);
    let providers = format!("{:?}", client.providers::<Indexer>());
    assert!(providers.starts_with("Providers {"), "{providers}");
    assert!(providers.contains("kind: \"indexer\""), "{providers}");
    assert!(providers.contains("SonarrClient"), "{providers}");
    let tags = format!("{:?}", client.tags());
    assert!(tags.starts_with("Resources {"), "{tags}");
    assert!(tags.contains("TagResource"), "{tags}");
    assert!(tags.contains("SonarrClient"), "{tags}");
    let naming = format!("{:?}", client.settings::<settings::Naming>());
    assert!(naming.starts_with("Settings {"), "{naming}");
    assert!(naming.contains("Naming"), "{naming}");
    assert!(naming.contains("SonarrClient"), "{naming}");
}

#[tokio::test]
async fn a_raw_request_labels_an_undecodable_answer_with_its_method() {
    let memory = memory();
    let client = client_for(&memory);
    for method in [Method::GET, Method::POST, Method::PUT, Method::DELETE] {
        memory.respond_with(method.clone(), "/{path}", Canned::text(200, "not json"));
        let error = client
            .request(method.clone(), ["api", "v3", "thing"])
            .send::<Value>()
            .await
            .unwrap_err();
        let Error::Deserialization { endpoint, .. } = error else {
            panic!("expected a decode failure, got {error:?}");
        };
        assert_eq!(endpoint, format!("{method} /{{path}}"));
    }
}

#[tokio::test]
async fn a_log_file_download_debugs_as_its_route_and_path() {
    let memory = memory();
    let client = client_for(&memory);
    let download = format!("{:?}", client.logs().update_file("sonarr.txt"));
    assert!(download.starts_with("LogFileDownload {"), "{download}");
    assert!(
        download.contains("GET /api/v3/log/file/update/{filename}"),
        "{download}"
    );
    assert!(download.contains("sonarr.txt"), "{download}");
}

/// The `page` query each blocklist page request in `memory` sent.
fn blocklist_pages(memory: &InMemory) -> Vec<Option<String>> {
    memory
        .requests()
        .iter()
        .filter(|request| request.method == Method::GET)
        .map(|request| query(request, "page").map(str::to_owned))
        .collect()
}

#[tokio::test]
async fn blocklist_clear_pages_through_all_entries() {
    // Page 1 is a full PAGE_SIZE (250) batch; the short-page check must NOT
    // stop the loop here. Page 2 is short (2 records), so the loop stops and
    // bulk-deletes all 252 ids. Exercises the multi-page continuation branch
    // (`page = page.saturating_add(1)`).
    let memory = memory();
    let page1: Vec<_> = (1..=250).map(|i| json!({"id": i})).collect();
    memory.respond(
        Method::GET,
        "/api/v3/blocklist",
        200,
        json!({
            "page": 1,
            "pageSize": 250,
            "totalRecords": 252,
            "records": page1
        }),
    );
    memory.respond(
        Method::GET,
        "/api/v3/blocklist",
        200,
        json!({
            "page": 2,
            "pageSize": 250,
            "totalRecords": 252,
            "records": [{"id": 251}, {"id": 252}]
        }),
    );
    memory.respond_with(Method::DELETE, "/api/v3/blocklist/bulk", empty(200));

    let cleared = client_for(&memory).blocklist().clear().await.unwrap();
    assert_eq!(cleared, 252);
    assert_eq!(
        blocklist_pages(&memory),
        [Some("1".to_owned()), Some("2".to_owned())]
    );
    let requests = memory.requests();
    let deletes: Vec<_> = requests
        .iter()
        .filter(|request| request.method == Method::DELETE)
        .collect();
    assert_eq!(deletes.len(), 1);
    assert_eq!(
        deletes[0].body,
        RecordedBody::Json(json!({"ids": (1..=252).collect::<Vec<_>>()}))
    );
}

#[tokio::test]
async fn blocklist_clear_pages_when_total_records_missing() {
    // Page 1 is a full PAGE_SIZE (250) batch with NO totalRecords in the
    // envelope. The loop must NOT stop here (a missing total cannot end
    // it early); it continues to page 2, gets a short page, then bulk-deletes
    // all 251 ids. Stopping at `ids.len() >= total` with total defaulting to
    // 0 would end after page 1.
    let memory = memory();
    let full_page: Vec<Value> = (1..=250).map(|i| json!({"id": i})).collect();
    memory.respond(
        Method::GET,
        "/api/v3/blocklist",
        200,
        json!({
            "page": 1,
            "pageSize": 250,
            "records": full_page
        }),
    );
    memory.respond(
        Method::GET,
        "/api/v3/blocklist",
        200,
        json!({
            "page": 2,
            "pageSize": 250,
            "records": [{"id": 251}]
        }),
    );
    memory.respond_with(Method::DELETE, "/api/v3/blocklist/bulk", empty(200));

    let cleared = client_for(&memory).blocklist().clear().await.unwrap();
    assert_eq!(cleared, 251);
    assert_eq!(
        blocklist_pages(&memory),
        [Some("1".to_owned()), Some("2".to_owned())]
    );
    let requests = memory.requests();
    let deletes: Vec<_> = requests
        .iter()
        .filter(|request| request.method == Method::DELETE)
        .collect();
    assert_eq!(deletes.len(), 1);
    assert_eq!(
        deletes[0].body,
        RecordedBody::Json(json!({"ids": (1..=251).collect::<Vec<_>>()}))
    );
}

#[tokio::test]
async fn quality_profile_update_without_id_errors_before_request() {
    let memory = memory();
    memory.respond_with(Method::PUT, "/api/v3/qualityprofile/{id}", empty(200));

    let profile = models::QualityProfileResource {
        id: None,
        ..Default::default()
    };
    let err = client_for(&memory)
        .quality_profiles()
        .update(profile)
        .await
        .unwrap_err();

    let Error::InvalidInput { message, .. } = err else {
        panic!("expected Error::InvalidInput, got {err:?}");
    };
    assert_eq!(
        message,
        "quality profile has no id; cannot target the update"
    );
    assert_eq!(memory.requests(), []);
}

#[tokio::test]
async fn command_episode_search_posts_expected_body() {
    let memory = memory();
    memory.respond(Method::POST, "/api/v3/command", 201, json!({"id": 7}));

    let cmd = client_for(&memory)
        .commands()
        .episode_search(ids([1, 2]))
        .await
        .unwrap();
    assert_eq!(cmd.id, Some(id(7)));
    assert_eq!(
        only_request(&memory).body,
        RecordedBody::Json(json!({"name": "EpisodeSearch", "episodeIds": [1, 2]}))
    );
}

#[tokio::test]
async fn command_triggers_post_their_body_and_return_the_queued_command() {
    let memory = memory();
    let client = client_for(&memory);
    let commands = client.commands();
    let expected = [
        json!({"name": "SeriesSearch", "seriesId": 3}),
        json!({"name": "SeasonSearch", "seriesId": 3, "seasonNumber": 2}),
        json!({"name": "MissingEpisodeSearch"}),
        json!({"name": "CutoffUnmetEpisodeSearch"}),
        json!({"name": "RefreshSeries", "seriesId": 3}),
        json!({"name": "RescanSeries", "seriesId": 3}),
        json!({"name": "RenameSeries", "seriesIds": [3]}),
    ];
    for number in 1..=expected.len() {
        memory.respond(Method::POST, "/api/v3/command", 201, json!({"id": number}));
    }

    let queued = [
        commands.series_search(id(3)).await.unwrap(),
        commands.season_search(id(3), 2).await.unwrap(),
        commands.missing_search().await.unwrap(),
        commands.cutoff_search().await.unwrap(),
        commands.refresh_series(Some(id(3))).await.unwrap(),
        commands.rescan_series(Some(id(3))).await.unwrap(),
        commands.rename_series(id(3)).await.unwrap(),
    ];

    let ids: Vec<_> = queued.iter().map(|command| command.id).collect();
    assert_eq!(
        ids,
        (1..=7).map(|number| Some(id(number))).collect::<Vec<_>>()
    );
    let bodies: Vec<_> = memory
        .requests()
        .into_iter()
        .map(|request| request.body)
        .collect();
    assert_eq!(bodies, expected.map(RecordedBody::Json));
}

#[tokio::test]
async fn command_cancel_sends_delete() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/command/{id}", empty(200));

    client_for(&memory).commands().cancel(id(9)).await.unwrap();
    assert_eq!(only_request(&memory).path, "/api/v3/command/9");
}

#[tokio::test]
async fn command_list_and_get_parse_indeterminate_and_unknown_results() {
    let memory = off_schema_memory();
    memory.respond(
        Method::GET,
        "/api/v3/command",
        200,
        json!([
            fixture("v3", "command_rss_sync"),
            {
                "id": 12,
                "name": "RefreshSeries",
                "commandName": "Refresh Series",
                "priority": "normal",
                "status": "completed",
                "result": "someFutureResult",
                "queued": "2026-10-18T12:05:00Z",
                "trigger": "manual"
            }
        ]),
    );
    memory.respond(
        Method::GET,
        "/api/v3/command/{id}",
        200,
        fixture("v3", "command_rss_sync"),
    );
    let client = client_for(&memory);
    let commands = client.commands().list().await.unwrap();
    assert_eq!(commands.len(), 2);
    assert_eq!(
        commands[0].result,
        Some(models::CommandResult::Indeterminate)
    );
    assert_eq!(
        commands[1].result,
        Some(models::CommandResult::Other("someFutureResult".to_string()))
    );
    let command = client.commands().get(id(11)).await.unwrap();
    assert_eq!(command.result, Some(models::CommandResult::Indeterminate));
    assert_eq!(
        sent(&memory),
        ["GET /api/v3/command", "GET /api/v3/command/11"]
    );
}

#[tokio::test]
async fn command_post_429_maps_to_rate_limited() {
    let memory = memory();
    memory.respond_with(Method::POST, "/api/v3/command", empty(429));

    let err = client_for(&memory).commands().rss_sync().await.unwrap_err();
    assert!(matches!(err, Error::RateLimited { .. }));
}

#[tokio::test]
async fn command_post_non_success_maps_to_api_error() {
    // A command POST answered with a non-429 error status maps to `Error::Api`
    // carrying the body, such as a 400 for an unknown command name.
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/command",
        400,
        json!({"message": "Unknown command"}),
    );

    let err = client_for(&memory).commands().rss_sync().await.unwrap_err();
    assert!(matches!(err, Error::Api(ref api) if api.status() == 400));
    assert_eq!(err.to_string(), "API error (400): Unknown command");
}

#[tokio::test]
async fn release_search_sends_an_episode_or_a_season() {
    let season = ReleaseSearch::Season {
        series_id: id(5),
        season_number: 0,
    };
    for (search, sent) in [
        (ReleaseSearch::Episode(id(9)), &[("episodeId", "9")][..]),
        (season, &[("seriesId", "5"), ("seasonNumber", "0")]),
    ] {
        let memory = memory();
        memory.respond(
            Method::GET,
            "/api/v3/release",
            200,
            json!([fixture("v3", "release")]),
        );

        let releases = client_for(&memory).releases().search(search).await.unwrap();
        assert_eq!(releases.len(), 1);
        assert_eq!(releases[0].guid, Some("g1".to_string()));
        let request = only_request(&memory);
        let pairs: Vec<(&str, &str)> = request
            .query
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        assert_eq!(pairs, sent, "{search:?}");
    }
}

#[test]
fn release_search_filters_name_an_episode_or_a_season_and_nothing_else() {
    let (series, episode) = (Some(id(5)), Some(id(9)));
    assert_eq!(
        ReleaseSearch::from_filters(None, episode, None).unwrap(),
        ReleaseSearch::Episode(id(9))
    );
    assert_eq!(
        ReleaseSearch::from_filters(series, None, Some(0)).unwrap(),
        ReleaseSearch::Season {
            series_id: id(5),
            season_number: 0
        }
    );
    for (series_id, episode_id, season_number) in [
        (None, None, None),
        (series, None, None),
        (None, None, Some(1)),
        (series, episode, None),
        (None, episode, Some(1)),
        (series, episode, Some(1)),
    ] {
        let error = ReleaseSearch::from_filters(series_id, episode_id, season_number).unwrap_err();
        assert!(
            matches!(&error, Error::InvalidInput { field, .. } if field == "search"),
            "{error:?}"
        );
    }
}

#[tokio::test]
async fn release_grab_posts_guid_and_indexer() {
    let memory = memory();
    // Sonarr echoes the request body back: the sent guid and indexerId
    // plus the defaults it serializes, with no title or quality.
    memory.respond(
        Method::POST,
        "/api/v3/release",
        200,
        fixture("v3", "release_grab"),
    );

    let release = client_for(&memory)
        .releases()
        .grab("abc".to_string(), id(3))
        .await
        .unwrap();
    assert_eq!(release.guid, Some("abc".to_string()));
    assert_eq!(release.indexer_id, Some(id(3)));
    assert_eq!(release.approved, Some(false));
    assert_eq!(release.protocol, Some(models::DownloadProtocol::Unknown));
    assert_eq!(release.title, None);
    let request = only_request(&memory);
    assert_eq!(json_body(&request)["guid"], json!("abc"));
    assert_eq!(json_body(&request)["indexerId"], json!(3));
}

#[tokio::test]
async fn release_grab_empty_200_body_is_a_decode_error() {
    let memory = memory();
    memory.respond_with(Method::POST, "/api/v3/release", empty(200));

    let err = client_for(&memory)
        .releases()
        .grab("abc".to_string(), id(3))
        .await
        .expect_err("an empty body is not a release");
    assert!(
        matches!(
            err,
            Error::Deserialization {
                endpoint: "POST /api/v3/release",
                ..
            }
        ),
        "got {err:?}"
    );
    let request = only_request(&memory);
    assert_eq!(json_body(&request)["guid"], json!("abc"));
    assert_eq!(json_body(&request)["indexerId"], json!(3));
}

#[tokio::test]
async fn indexers_list_parses_collection() {
    let memory = memory();
    let newznab = fixture("v3", "indexer");
    let mut torznab = fixture("v3", "indexer");
    torznab["id"] = 2.into();
    torznab["name"] = "Rarbg".into();
    torznab["implementation"] = "Torznab".into();
    torznab["protocol"] = "torrent".into();
    memory.respond(
        Method::GET,
        "/api/v3/{kind}",
        200,
        json!([newznab, torznab]),
    );

    let indexers = client_for(&memory)
        .providers::<Indexer>()
        .list()
        .await
        .unwrap();
    assert_eq!(indexers.len(), 2);
    assert_eq!(indexers[0].name, Some("Newznab".to_string()));
    assert_eq!(only_request(&memory).path, "/api/v3/indexer");
}

#[tokio::test]
async fn indexer_get_parses_fields() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/{kind}/{id}",
        200,
        fixture("v3", "provider_with_secret"),
    );

    let indexer = client_for(&memory)
        .providers::<Indexer>()
        .get(id(1))
        .await
        .unwrap();
    // Core stays faithful: the raw secret is present, and redaction happens at display.
    let fields = indexer.fields.unwrap();
    assert_eq!(fields[0].value, Some(json!("synthetic-secret-3f9a")));
    assert_eq!(only_request(&memory).path, "/api/v3/indexer/1");
}

#[tokio::test]
async fn indexer_delete_issues_delete() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/{kind}/{id}", empty(200));

    client_for(&memory)
        .providers::<Indexer>()
        .delete(id(7))
        .await
        .unwrap();
    assert_eq!(only_request(&memory).path, "/api/v3/indexer/7");
}

#[tokio::test]
async fn download_clients_list_parses_collection() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/{kind}",
        200,
        json!([fixture("v3", "download_client")]),
    );

    let clients = client_for(&memory)
        .providers::<DownloadClient>()
        .list()
        .await
        .unwrap();
    assert_eq!(clients.len(), 1);
    assert_eq!(clients[0].name, Some("sab".to_string()));
    assert_eq!(only_request(&memory).path, "/api/v3/downloadclient");
}

#[tokio::test]
async fn download_client_delete_issues_delete() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/{kind}/{id}", empty(200));

    client_for(&memory)
        .providers::<DownloadClient>()
        .delete(id(9))
        .await
        .unwrap();
    assert_eq!(only_request(&memory).path, "/api/v3/downloadclient/9");
}

#[tokio::test]
async fn indexer_schema_parses_templates() {
    let memory = memory();
    let mut newznab = fixture("v3", "indexer");
    newznab["id"] = 0.into();
    let mut torznab = newznab.clone();
    torznab["implementation"] = "Torznab".into();
    torznab["configContract"] = "TorznabSettings".into();
    torznab["protocol"] = "torrent".into();
    memory.respond(
        Method::GET,
        "/api/v3/{kind}/schema",
        200,
        json!([newznab, torznab]),
    );

    let templates = client_for(&memory)
        .providers::<Indexer>()
        .schema()
        .await
        .unwrap();
    assert_eq!(templates.len(), 2);
    assert_eq!(templates[0].implementation, Some("Newznab".to_string()));
    assert_eq!(only_request(&memory).path, "/api/v3/indexer/schema");
}

#[tokio::test]
async fn indexer_test_valid_returns_ok() {
    let memory = memory();
    // Testing an indexer fetches the resource first, then POSTs it to `/test`.
    memory.respond(
        Method::GET,
        "/api/v3/{kind}/{id}",
        200,
        json!({"id": 1, "name": "Newznab"}),
    );
    memory.respond_with(Method::POST, "/api/v3/{kind}/test", empty(200));

    let result = client_for(&memory)
        .providers::<Indexer>()
        .test(id(1), models::ForceTest::No)
        .await
        .unwrap();
    assert!(result.is_valid);
    assert_eq!(
        result.validation_failures,
        [] as [ProviderValidationFailure; 0]
    );
    assert_eq!(
        sent(&memory),
        ["GET /api/v3/indexer/1", "POST /api/v3/indexer/test"]
    );
}

#[tokio::test]
async fn indexer_test_invalid_parses_validation_failures() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/{kind}/{id}",
        200,
        json!({"id": 2, "name": "Bad"}),
    );
    memory.respond(
        Method::POST,
        "/api/v3/{kind}/test",
        400,
        json!([
            {"propertyName": "apiKey", "errorMessage": "Unable to connect", "severity": "error"}
        ]),
    );

    let result = client_for(&memory)
        .providers::<Indexer>()
        .test(id(2), models::ForceTest::No)
        .await
        .unwrap();
    assert!(!result.is_valid);
    assert_eq!(result.validation_failures.len(), 1);
    assert_eq!(result.validation_failures[0].property_name, "apiKey");
    assert_eq!(
        result.validation_failures[0].error_message,
        "Unable to connect"
    );
    assert_eq!(
        sent(&memory),
        ["GET /api/v3/indexer/2", "POST /api/v3/indexer/test"]
    );
}

#[tokio::test]
async fn indexer_test_400_surfaces_severity_and_is_warning() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/{kind}/{id}",
        200,
        json!({"id": 2, "name": "Bad"}),
    );
    memory.respond(
        Method::POST,
        "/api/v3/{kind}/test",
        400,
        json!([
            {"propertyName": "categories", "errorMessage": "No categories", "isWarning": true, "severity": "warning"}
        ]),
    );

    let result = client_for(&memory)
        .providers::<Indexer>()
        .test(id(2), models::ForceTest::No)
        .await
        .unwrap();
    assert!(!result.is_valid);
    let failure = &result.validation_failures[0];
    assert_eq!(failure.property_name, "categories");
    assert_eq!(failure.error_message, "No categories");
    assert_eq!(failure.severity, "warning");
    assert!(failure.is_warning);
}

/// Queues `POST /api/v3/{kind}/testall` answering `status` with `body`, and
/// the `GET /api/v3/{kind}` list the client backfills names from.
fn respond_test_all(memory: &InMemory, status: u16, body: Value, list: Value) {
    memory.respond(Method::POST, "/api/v3/{kind}/testall", status, body);
    memory.respond(Method::GET, "/api/v3/{kind}", 200, list);
}

/// Asserts the testall sweep for `kind` posted to its testall path and read
/// its list for names.
fn assert_testall_sent(memory: &InMemory, kind: &str) {
    assert_eq!(
        sent(memory),
        [
            format!("POST /api/v3/{kind}/testall"),
            format!("GET /api/v3/{kind}")
        ]
    );
}

#[expect(
    clippy::indexing_slicing,
    reason = "a panicking index is the assertion in this test helper"
)]
fn assert_mixed_results<Id: Copy + Into<i32>>(results: &[ProviderTestAllResult<Id>]) {
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].id.into(), 1);
    assert_eq!(results[0].name, "good");
    assert!(results[0].is_valid);
    assert_eq!(
        results[0].validation_failures,
        [] as [ProviderValidationFailure; 0]
    );
    assert_eq!(results[1].id.into(), 2);
    assert_eq!(results[1].name, "bad");
    assert!(!results[1].is_valid);
    assert_eq!(results[1].validation_failures.len(), 1);
    let failure = &results[1].validation_failures[0];
    assert_eq!(failure.property_name, "host");
    assert_eq!(failure.error_message, "Unable to connect");
    assert_eq!(failure.severity, "error");
    assert!(!failure.is_warning);
}

#[tokio::test]
async fn download_client_testall_parses_per_provider_results() {
    let memory = memory();
    let mut answer = fixture("v3", "provider_test_all_mixed");
    answer[1]["validationFailures"][0]["errorMessage"] = "refused".into();
    respond_test_all(
        &memory,
        400,
        answer,
        json!([{"id": 1, "name": "sab"}, {"id": 2, "name": "qbit"}]),
    );

    let results = client_for(&memory)
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].name, "sab");
    assert!(results[0].is_valid);
    assert_eq!(results[1].name, "qbit");
    assert!(!results[1].is_valid);
    assert_eq!(results[1].validation_failures[0].property_name, "host");
    assert_eq!(results[1].validation_failures[0].error_message, "refused");
    assert_testall_sent(&memory, "downloadclient");
}

#[tokio::test]
async fn test_all_200_all_valid_returns_ok() {
    let memory = memory();
    let mut answer = fixture("v3", "provider_test_all_mixed");
    answer[1]["isValid"] = true.into();
    answer[1]["validationFailures"] = json!([]);
    respond_test_all(
        &memory,
        200,
        answer,
        fixture("v3", "provider_list_good_bad"),
    );

    let results = client_for(&memory)
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].name, "good");
    assert_eq!(results[1].name, "bad");
    assert!(results.iter().all(|r| r.is_valid));
    assert!(results.iter().all(|r| r.validation_failures.is_empty()));
}

#[tokio::test]
async fn indexer_testall_400_with_results_returns_ok_with_names() {
    let memory = memory();
    respond_test_all(
        &memory,
        400,
        fixture("v3", "provider_test_all_mixed"),
        fixture("v3", "provider_list_good_bad"),
    );
    let results = client_for(&memory)
        .providers::<Indexer>()
        .test_all()
        .await
        .unwrap();
    assert_mixed_results(&results);
    assert_testall_sent(&memory, "indexer");
}

#[tokio::test]
async fn download_client_testall_400_with_results_returns_ok_with_names() {
    let memory = memory();
    respond_test_all(
        &memory,
        400,
        fixture("v3", "provider_test_all_mixed"),
        fixture("v3", "provider_list_good_bad"),
    );
    let results = client_for(&memory)
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap();
    assert_mixed_results(&results);
    assert_testall_sent(&memory, "downloadclient");
}

#[tokio::test]
async fn notification_testall_400_with_results_returns_ok_with_names() {
    let memory = memory();
    respond_test_all(
        &memory,
        400,
        fixture("v3", "provider_test_all_mixed"),
        fixture("v3", "provider_list_good_bad"),
    );
    let results = client_for(&memory)
        .providers::<Notification>()
        .test_all()
        .await
        .unwrap();
    assert_mixed_results(&results);
    assert_testall_sent(&memory, "notification");
}

#[tokio::test]
async fn test_all_unknown_id_keeps_empty_name() {
    let memory = memory();
    respond_test_all(
        &memory,
        200,
        json!([
            {"id": 4, "isValid": true, "validationFailures": []},
            {"id": 9, "isValid": true, "validationFailures": []}
        ]),
        json!([{"id": 4, "name": "NZBgeek"}]),
    );

    let results = client_for(&memory)
        .providers::<Indexer>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].name, "NZBgeek");
    assert_eq!(results[1].name, ""); // id not in the list stays blank
}

#[tokio::test]
async fn test_all_400_without_results_array_is_api_error() {
    let memory = memory();
    let body = r#"{"type":"https://tools.ietf.org/html/rfc9110#section-15.5.1","title":"One or more validation errors occurred.","status":400}"#;
    memory.respond_with(
        Method::POST,
        "/api/v3/{kind}/testall",
        Canned::text(400, body).header("content-type", "application/problem+json"),
    );

    let err = client_for(&memory)
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap_err();
    let Error::Api(api) = err else {
        panic!("expected Error::Api, got {err:?}");
    };
    let (status, message) = (api.status(), api.message().to_owned());
    assert_eq!(status, 400);
    assert!(message.contains(body), "message was {message:?}");
    assert_eq!(only_request(&memory).path, "/api/v3/downloadclient/testall");
}

#[tokio::test]
async fn test_all_400_with_non_results_array_is_api_error() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/{kind}/testall",
        400,
        json!([
            {"propertyName": "name", "errorMessage": "Should be unique"}
        ]),
    );

    let err = client_for(&memory)
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap_err();
    let Error::Api(api) = err else {
        panic!("expected Error::Api, got {err:?}");
    };
    let (status, message) = (api.status(), api.message().to_owned());
    assert_eq!(status, 400);
    assert!(message.contains("Should be unique"));
}

#[tokio::test]
async fn test_all_parses_null_failures_and_missing_severity() {
    let memory = memory();
    respond_test_all(
        &memory,
        400,
        json!([
            {"id": 1, "isValid": true, "validationFailures": null},
            {"id": 2, "isValid": false, "validationFailures": [
                {"propertyName": "tvCategory", "errorMessage": "Category does not exist",
                 "severity": "warning", "isWarning": true},
                {"propertyName": "host", "errorMessage": "Unable to connect"}
            ]}
        ]),
        fixture("v3", "provider_list_good_bad"),
    );

    let results = client_for(&memory)
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap();
    assert_eq!(
        results[0].validation_failures,
        [] as [ProviderValidationFailure; 0]
    );
    let failures = &results[1].validation_failures;
    assert_eq!(failures.len(), 2);
    assert_eq!(failures[0].severity, "warning");
    assert!(failures[0].is_warning);
    assert_eq!(failures[1].severity, "");
    assert!(!failures[1].is_warning);
}

#[tokio::test]
async fn test_all_reads_is_warning_from_custom_state() {
    let memory = memory();
    respond_test_all(
        &memory,
        400,
        json!([
            {"id": 2, "isValid": false, "validationFailures": [
                {
                    "propertyName": "tvCategory",
                    "errorMessage": "Category does not exist",
                    "severity": "error",
                    "customState": {"isWarning": true}
                },
                {
                    "propertyName": "host",
                    "errorMessage": "Unable to connect",
                    "severity": "error",
                    "customState": null
                }
            ]}
        ]),
        json!([{"id": 2, "name": "qBittorrent"}]),
    );

    let results = client_for(&memory)
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap();
    let failures = &results[0].validation_failures;
    assert_eq!(failures[0].severity, "error");
    assert!(failures[0].is_warning);
    assert_eq!(failures[1].severity, "error");
    assert!(!failures[1].is_warning);
}

#[tokio::test]
async fn test_all_429_maps_to_rate_limited() {
    let memory = memory();
    memory.respond_with(
        Method::POST,
        "/api/v3/{kind}/testall",
        empty(429).header("Retry-After", "7"),
    );

    let err = client_for(&memory)
        .providers::<DownloadClient>()
        .test_all()
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after } if retry_after == std::time::Duration::from_secs(7)
        ),
        "expected RateLimited, got {err:?}"
    );
}

#[tokio::test]
async fn provider_test_429_maps_to_rate_limited() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/{kind}/{id}", 200, json!({"id": 1}));
    memory.respond_with(Method::POST, "/api/v3/{kind}/test", empty(429));

    let err = client_for(&memory)
        .providers::<Indexer>()
        .test(id(1), models::ForceTest::No)
        .await
        .unwrap_err();
    assert!(matches!(err, Error::RateLimited { .. }));
    assert_eq!(
        sent(&memory),
        ["GET /api/v3/indexer/1", "POST /api/v3/indexer/test"]
    );
}

#[tokio::test]
async fn naming_config_get_parses() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/config/naming",
        200,
        fixture("v3", "naming_config"),
    );
    let cfg = client_for(&memory)
        .settings::<settings::Naming>()
        .get()
        .await
        .expect("get naming config");
    assert_eq!(cfg.id, Some(1));
    assert_eq!(cfg.rename_episodes, Some(true));
}

#[tokio::test]
async fn naming_config_examples_parses_body() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/config/naming/examples",
        200,
        fixture("v3", "naming_examples"),
    );

    let examples = client_for(&memory)
        .settings::<settings::Naming>()
        .examples(settings::NamingExamplesQuery::default())
        .await
        .unwrap();
    let some = |value: &str| Some(value.to_string());
    assert_eq!(
        examples.single_episode_example,
        some("The Series Title's! (2010) - S01E01 - Episode Title (1) [HDTV-720p Proper]")
    );
    assert_eq!(
        examples.multi_episode_example,
        some("The Series Title's! (2010) - S01E01-E02-E03 - Episode Title [HDTV-720p Proper]")
    );
    assert_eq!(examples.daily_episode_example, None);
    assert_eq!(
        examples.anime_episode_example,
        some("The Series Title's! (2010) - S01E01 - 001 - Episode Title (1) [HDTV-720p v2]")
    );
    assert_eq!(
        examples.anime_multi_episode_example,
        some(
            "The Series Title's! (2010) - S01E01-E02-E03 - 001-002-003 - Episode Title [HDTV-720p v2]"
        )
    );
    assert_eq!(
        examples.series_folder_example,
        some("The Series Title's! (2010)")
    );
    assert_eq!(examples.season_folder_example, some("Season 01"));
    assert_eq!(examples.specials_folder_example, some("Specials"));
    assert!(examples.extra.is_empty());
}

#[tokio::test]
async fn api_info_get_parses_current_and_deprecated_versions() {
    let cases = [
        (
            json!({"current": "v5", "deprecated": ["v3"]}),
            "v5",
            vec!["v3".to_string()],
        ),
        (json!({"current": "v3", "deprecated": []}), "v3", vec![]),
    ];
    for (body, current, deprecated) in cases {
        let memory = memory();
        memory.respond(Method::GET, "/api", 200, body);

        let info = client_for(&memory).system().api_info().await.unwrap();
        assert_eq!(info.current, Some(current.to_string()));
        assert_eq!(info.deprecated, Some(deprecated));
        assert!(info.extra.is_empty());
        assert_eq!(only_request(&memory).path, "/api");
    }
}

#[tokio::test]
async fn naming_config_examples_429_maps_to_rate_limited() {
    let memory = memory();
    memory.respond_with(Method::GET, "/api/v3/config/naming/examples", empty(429));

    let err = client_for(&memory)
        .settings::<settings::Naming>()
        .examples(settings::NamingExamplesQuery::default())
        .await
        .unwrap_err();
    assert!(matches!(err, Error::RateLimited { .. }));
}

#[tokio::test]
async fn media_management_config_get_parses() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/config/mediamanagement",
        200,
        fixture("v3", "media_management_config"),
    );
    let cfg = client_for(&memory)
        .settings::<settings::MediaManagement>()
        .get()
        .await
        .expect("get media management config");
    assert_eq!(cfg.id, Some(1));
    assert_eq!(cfg.copy_using_hardlinks, Some(true));
}

#[tokio::test]
async fn naming_config_set_round_trips() {
    let memory = memory();
    let mut naming = fixture("v3", "naming_config");
    naming["renameEpisodes"] = false.into();
    naming["seasonFolderFormat"] = "S{season:00}".into();
    memory.respond(Method::PUT, "/api/v3/config/naming/{id}", 200, naming);
    let cfg = models::NamingConfigResource {
        id: Some(1),
        rename_episodes: Some(true),
        ..models::NamingConfigResource::default()
    };
    let updated = client_for(&memory)
        .settings::<settings::Naming>()
        .update(cfg)
        .await
        .expect("set naming config");
    assert_eq!(updated.id, Some(1));
    assert_eq!(updated.rename_episodes, Some(false));
    assert_eq!(
        updated.season_folder_format,
        Some("S{season:00}".to_string())
    );
    assert_eq!(only_request(&memory).path, "/api/v3/config/naming/1");
}

#[tokio::test]
async fn naming_config_set_without_id_errors_without_request() {
    let memory = memory();
    let cfg = models::NamingConfigResource::default(); // id: None
    let err = client_for(&memory)
        .settings::<settings::Naming>()
        .update(cfg)
        .await
        .expect_err("missing id must error");
    let Error::InvalidInput { message, .. } = err else {
        panic!("expected Error::InvalidInput, got {err:?}");
    };
    assert_eq!(
        message,
        "config resource has no id; cannot target the singleton PUT"
    );
    assert_eq!(memory.requests(), []);
}

#[tokio::test]
async fn media_management_config_set_sends_resource_body() {
    let memory = memory();
    let body = json!({
        "id": 3,
        "recycleBin": "/recycle",
        "copyUsingHardlinks": true
    });
    memory.respond(
        Method::PUT,
        "/api/v3/config/mediamanagement/{id}",
        200,
        &body,
    );
    let cfg = models::MediaManagementConfigResource {
        id: Some(3),
        recycle_bin: Some("/recycle".to_string()),
        copy_using_hardlinks: Some(true),
        ..Default::default()
    };
    let updated = client_for(&memory)
        .settings::<settings::MediaManagement>()
        .update(cfg)
        .await
        .expect("set media management config");
    assert_eq!(updated.id, Some(3));
    assert_eq!(updated.recycle_bin, Some("/recycle".to_string()));
    assert_eq!(updated.copy_using_hardlinks, Some(true));
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/config/mediamanagement/3");
    assert_eq!(request.body, RecordedBody::Json(body));
}

#[tokio::test]
async fn indexer_config_get_parses() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/config/indexer",
        200,
        fixture("v3", "indexer_config"),
    );
    let cfg = client_for(&memory)
        .settings::<settings::Indexer>()
        .get()
        .await
        .expect("get indexer config");
    assert_eq!(cfg.id, Some(1));
    assert_eq!(cfg.minimum_age, Some(5));
    assert_eq!(cfg.retention, Some(1500));
    assert_eq!(cfg.rss_sync_interval, Some(15));
}

#[tokio::test]
async fn indexer_config_set_sends_resource_body() {
    let memory = memory();
    let mut indexer_config = fixture("v3", "indexer_config");
    indexer_config["id"] = 3.into();
    memory.respond(
        Method::PUT,
        "/api/v3/config/indexer/{id}",
        200,
        indexer_config,
    );
    let cfg = models::IndexerConfigResource {
        id: Some(3),
        minimum_age: Some(5),
        retention: Some(1500),
        ..Default::default()
    };
    let updated = client_for(&memory)
        .settings::<settings::Indexer>()
        .update(cfg)
        .await
        .expect("set indexer config");
    assert_eq!(updated.id, Some(3));
    assert_eq!(updated.minimum_age, Some(5));
    assert_eq!(updated.retention, Some(1500));
    assert_eq!(updated.rss_sync_interval, Some(15));
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/config/indexer/3");
    assert_eq!(
        request.body,
        RecordedBody::Json(json!({
            "id": 3,
            "minimumAge": 5,
            "retention": 1500
        }))
    );
}

#[tokio::test]
async fn download_client_config_get_parses() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/config/downloadclient",
        200,
        fixture("v3", "download_client_config"),
    );
    let cfg = client_for(&memory)
        .settings::<settings::DownloadClient>()
        .get()
        .await
        .expect("get download client config");
    assert_eq!(cfg.id, Some(1));
    assert_eq!(cfg.enable_completed_download_handling, Some(true));
    assert_eq!(cfg.auto_redownload_failed, Some(false));
    assert_eq!(
        cfg.download_client_working_folders,
        Some("_UNPACK_|_FAILED_".to_string())
    );
}

#[tokio::test]
async fn download_client_config_set_sends_resource_body() {
    let memory = memory();
    let body = json!({
        "id": 3,
        "enableCompletedDownloadHandling": true,
        "autoRedownloadFailed": false
    });
    memory.respond(
        Method::PUT,
        "/api/v3/config/downloadclient/{id}",
        200,
        &body,
    );
    let cfg = models::DownloadClientConfigResource {
        id: Some(3),
        enable_completed_download_handling: Some(true),
        auto_redownload_failed: Some(false),
        ..Default::default()
    };
    let updated = client_for(&memory)
        .settings::<settings::DownloadClient>()
        .update(cfg)
        .await
        .expect("set download client config");
    assert_eq!(updated.id, Some(3));
    assert_eq!(updated.enable_completed_download_handling, Some(true));
    assert_eq!(updated.auto_redownload_failed, Some(false));
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/config/downloadclient/3");
    assert_eq!(request.body, RecordedBody::Json(body));
}

#[tokio::test]
async fn import_list_config_get_parses() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/config/importlist",
        200,
        fixture("v3", "import_list_config"),
    );
    let cfg = client_for(&memory)
        .settings::<settings::ImportList>()
        .get()
        .await
        .expect("get import list config");
    assert_eq!(cfg.id, Some(1));
    assert_eq!(
        cfg.list_sync_level,
        Some(models::ListSyncLevelType::LogOnly)
    );
    assert_eq!(cfg.list_sync_tag, Some(4));
}

#[tokio::test]
async fn import_list_config_set_sends_resource_body() {
    let memory = memory();
    let body = json!({
        "id": 3,
        "listSyncLevel": "keepAndTag",
        "listSyncTag": 7
    });
    memory.respond(Method::PUT, "/api/v3/config/importlist/{id}", 200, &body);
    let cfg = models::ImportListConfigResource {
        id: Some(3),
        list_sync_level: Some(models::ListSyncLevelType::KeepAndTag),
        list_sync_tag: Some(7),
        ..Default::default()
    };
    let updated = client_for(&memory)
        .settings::<settings::ImportList>()
        .update(cfg)
        .await
        .expect("set import list config");
    assert_eq!(updated.id, Some(3));
    assert_eq!(
        updated.list_sync_level,
        Some(models::ListSyncLevelType::KeepAndTag)
    );
    assert_eq!(updated.list_sync_tag, Some(7));
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/config/importlist/3");
    assert_eq!(request.body, RecordedBody::Json(body));
}

#[tokio::test]
async fn config_set_validation_failure_is_api_error() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/config/naming/{id}",
        400,
        json!([
            {"propertyName": "standardEpisodeFormat", "errorMessage": "Invalid format"}
        ]),
    );
    let cfg = models::NamingConfigResource {
        id: Some(1),
        ..models::NamingConfigResource::default()
    };
    let err = client_for(&memory)
        .settings::<settings::Naming>()
        .update(cfg)
        .await
        .expect_err("validation should fail");
    let Error::Api(api) = err else {
        panic!("expected Api error, got {err:?}");
    };
    let (status, message) = (api.status(), api.message().to_owned());
    assert_eq!(status, 400);
    assert!(
        message.contains("Invalid format"),
        "body preserved: {message}"
    );
}

#[tokio::test]
async fn config_get_rate_limited_maps() {
    let memory = memory();
    memory.respond_with(Method::GET, "/api/v3/config/naming", empty(429));
    let err = client_for(&memory)
        .settings::<settings::Naming>()
        .get()
        .await
        .expect_err("429 should error");
    assert!(
        matches!(err, Error::RateLimited { .. }),
        "expected RateLimited, got {err:?}"
    );
}

#[tokio::test]
async fn delay_profiles_list_parses() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/delayprofile",
        200,
        json!([fixture("v3", "delay_profile")]),
    );
    let profiles = client_for(&memory).delay_profiles().list().await.unwrap();
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].id, Some(id(1)));
}

#[tokio::test]
async fn delay_profile_create_round_trips() {
    let memory = memory();
    let mut answer = fixture("v3", "delay_profile");
    answer["id"] = 4.into();
    answer["enableTorrent"] = true.into();
    answer["order"] = 2.into();
    memory.respond(Method::POST, "/api/v3/delayprofile", 201, answer);
    let profile = models::DelayProfileResource {
        enable_usenet: Some(true),
        ..models::DelayProfileResource::default()
    };
    let created = client_for(&memory)
        .delay_profiles()
        .create(profile)
        .await
        .unwrap();
    assert_eq!(created.id, Some(id(4)));
}

#[tokio::test]
async fn delay_profile_update_without_id_errors_without_request() {
    let memory = memory();
    let profile = models::DelayProfileResource::default(); // id: None
    let err = client_for(&memory)
        .delay_profiles()
        .update(profile)
        .await
        .expect_err("missing id must error");
    assert!(
        matches!(err, Error::InvalidInput { .. }),
        "expected Error::InvalidInput, got {err:?}"
    );
    assert_eq!(memory.requests(), []);
}

#[tokio::test]
async fn delay_profile_update_validation_is_api_error() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/delayprofile/{id}",
        400,
        json!([
            {"propertyName": "usenetDelay", "errorMessage": "Invalid"}
        ]),
    );
    let profile = models::DelayProfileResource {
        id: Some(id(1)),
        ..models::DelayProfileResource::default()
    };
    let err = client_for(&memory)
        .delay_profiles()
        .update(profile)
        .await
        .expect_err("validation should fail");
    assert!(
        matches!(err, Error::Api(ref api) if api.status() == 400),
        "got {err:?}"
    );
    assert_eq!(only_request(&memory).path, "/api/v3/delayprofile/1");
}

#[tokio::test]
async fn delay_profile_delete_sends_request() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/delayprofile/{id}", empty(200));
    client_for(&memory)
        .delay_profiles()
        .delete(id(3))
        .await
        .unwrap();
    assert_eq!(only_request(&memory).path, "/api/v3/delayprofile/3");
}

#[tokio::test]
async fn delay_profile_reorder_returns_list() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/delayprofile/reorder/{id}",
        200,
        json!([
            {"id": 1, "order": 1}, {"id": 2, "order": 2}
        ]),
    );
    let list = client_for(&memory)
        .delay_profiles()
        .reorder(id(2), Some(id(1)))
        .await
        .unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(only_request(&memory).path, "/api/v3/delayprofile/reorder/2");
}

#[tokio::test]
async fn quality_definitions_list_and_bulk_update() {
    let memory = memory();
    let definitions = fixture("v3", "quality_definitions");
    memory.respond(
        Method::GET,
        "/api/v3/qualitydefinition",
        200,
        json!([definitions[0]]),
    );
    // Sonarr answers 202 with every definition after the update.
    memory.respond(
        Method::PUT,
        "/api/v3/qualitydefinition/update",
        202,
        definitions,
    );
    let client = client_for(&memory);
    let defs = client.quality_definitions().list().await.unwrap();
    assert_eq!(defs.len(), 1);
    let updated = client
        .quality_definitions()
        .bulk_update(defs)
        .await
        .unwrap();
    assert_eq!(updated.len(), 2);
    assert_eq!(updated[0].id, Some(id(1)));
    assert_eq!(updated[0].max_size, Some(100.0));
    assert_eq!(updated[1].title, Some("HDTV-720p".to_string()));
    assert_eq!(updated[1].weight, Some(6));
    assert_eq!(updated[1].max_size, None);
    assert_eq!(updated[1].quality.as_ref().unwrap().resolution, Some(720));
}

#[tokio::test]
async fn quality_definitions_update_202_empty_array_is_an_empty_vec() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/qualitydefinition/update",
        202,
        json!([]),
    );
    let updated = client_for(&memory)
        .quality_definitions()
        .bulk_update(vec![])
        .await
        .unwrap();
    assert_eq!(updated, [] as [models::QualityDefinitionResource; 0]);
    assert_eq!(only_request(&memory).body, RecordedBody::Json(json!([])));
}

#[tokio::test]
async fn quality_definitions_update_202_empty_body_is_an_empty_vec() {
    let memory = memory();
    memory.respond_with(Method::PUT, "/api/v3/qualitydefinition/update", empty(202));
    let updated = client_for(&memory)
        .quality_definitions()
        .bulk_update(vec![])
        .await
        .unwrap();
    assert_eq!(updated, [] as [models::QualityDefinitionResource; 0]);
    assert_eq!(only_request(&memory).body, RecordedBody::Json(json!([])));
}

#[tokio::test]
async fn quality_definition_limits_parses() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/qualitydefinition/limits",
        200,
        json!({"min": 0, "max": 1000}),
    );
    let limits = client_for(&memory)
        .quality_definitions()
        .limits()
        .await
        .unwrap();
    assert_eq!(limits.max, Some(1000));
}

#[tokio::test]
async fn quality_profile_schema_parses() {
    let memory = memory();
    let mut template = fixture("v3", "quality_profile");
    template["id"] = 0.into();
    template["name"] = Value::Null;
    memory.respond(Method::GET, "/api/v3/qualityprofile/schema", 200, template);
    let schema = client_for(&memory)
        .quality_profiles()
        .schema()
        .await
        .unwrap();
    assert_eq!(schema.upgrade_allowed, Some(true));
}

#[tokio::test]
async fn quality_profile_create_round_trips() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/qualityprofile",
        201,
        fixture("v3", "quality_profile"),
    );
    let profile = models::QualityProfileResource {
        name: Some("HD".to_string()),
        ..models::QualityProfileResource::default()
    };
    let created = client_for(&memory)
        .quality_profiles()
        .create(profile)
        .await
        .unwrap();
    assert_eq!(created.id, Some(id(7)));
}

#[tokio::test]
async fn release_profiles_list_and_create_and_delete() {
    let memory = memory();
    let listed = fixture("v3", "release_profile");
    let mut answer = listed.clone();
    answer["id"] = 2.into();
    answer["name"] = "New".into();
    memory.respond(Method::GET, "/api/v3/releaseprofile", 200, json!([listed]));
    memory.respond(Method::POST, "/api/v3/releaseprofile", 201, answer);
    memory.respond_with(Method::DELETE, "/api/v3/releaseprofile/{id}", empty(200));
    let client = client_for(&memory);
    assert_eq!(client.release_profiles().list().await.unwrap().len(), 1);
    let profile = models::ReleaseProfileResource {
        name: Some("New".to_string()),
        ..models::ReleaseProfileResource::default()
    };
    let created = client.release_profiles().create(profile).await.unwrap();
    assert_eq!(created.id, Some(id(2)));
    client.release_profiles().delete(id(2)).await.unwrap();
    assert_eq!(
        sent(&memory),
        [
            "GET /api/v3/releaseprofile",
            "POST /api/v3/releaseprofile",
            "DELETE /api/v3/releaseprofile/2"
        ]
    );
}

#[tokio::test]
async fn release_profile_update_without_id_errors_without_request() {
    let memory = memory();
    let profile = models::ReleaseProfileResource::default(); // id: None
    let err = client_for(&memory)
        .release_profiles()
        .update(profile)
        .await
        .expect_err("missing id must error");
    assert!(
        matches!(err, Error::InvalidInput { .. }),
        "expected Error::InvalidInput, got {err:?}"
    );
    assert_eq!(memory.requests(), []);
}

#[tokio::test]
async fn notifications_list_parses_collection() {
    let memory = memory();
    let discord = fixture("v3", "notification");
    let mut plex = fixture("v3", "notification");
    plex["id"] = 2.into();
    plex["name"] = "Plex".into();
    plex["implementation"] = "PlexServer".into();
    memory.respond(Method::GET, "/api/v3/{kind}", 200, json!([discord, plex]));

    let data = client_for(&memory)
        .providers::<Notification>()
        .list()
        .await
        .unwrap();
    assert_eq!(data.len(), 2);
    assert_eq!(data[0].name, Some("Discord".to_string()));
    assert_eq!(data[1].implementation, Some("PlexServer".to_string()));
    assert_eq!(only_request(&memory).path, "/api/v3/notification");
}

#[tokio::test]
async fn custom_formats_list_parses_collection() {
    let memory = memory();
    let x265 = fixture("v3", "custom_format");
    let mut remux = fixture("v3", "custom_format");
    remux["id"] = 2.into();
    remux["name"] = "Remux".into();
    memory.respond(
        Method::GET,
        "/api/v3/customformat",
        200,
        json!([x265, remux]),
    );

    let data = client_for(&memory).custom_formats().list().await.unwrap();
    assert_eq!(data.len(), 2);
    assert_eq!(data[0].name, Some("x265".to_string()));
}

#[tokio::test]
async fn tasks_list_parses_collection() {
    let memory = memory();
    let backup = fixture("v3", "task");
    let mut refresh = fixture("v3", "task");
    refresh["id"] = 2.into();
    refresh["name"] = "Refresh Series".into();
    refresh["taskName"] = "RefreshSeries".into();
    refresh["interval"] = 720.into();
    memory.respond(
        Method::GET,
        "/api/v3/system/task",
        200,
        json!([backup, refresh]),
    );

    let data = client_for(&memory).system().tasks().await.unwrap();
    assert_eq!(data.len(), 2);
    assert_eq!(data[0].name, Some("Backup".to_string()));
    assert_eq!(data[1].interval, Some(720));
}

#[tokio::test]
async fn remote_path_mappings_list_parses_collection() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/remotepathmapping",
        200,
        json!([fixture("v3", "remote_path_mapping")]),
    );

    let data = client_for(&memory)
        .remote_path_mappings()
        .list()
        .await
        .unwrap();
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].host, Some("nas".to_string()));
    assert_eq!(data[0].local_path, Some("/data".to_string()));
}

#[tokio::test]
async fn logs_sends_paging_and_parses() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/log", 200, fixture("v3", "log_page"));

    let paging = Paging {
        page: Some(2),
        page_size: Some(50),
        ..Default::default()
    };
    let data = client_for(&memory).logs().list(paging, None).await.unwrap();
    assert_eq!(data.page, Some(2));
    assert_eq!(data.total_records, Some(100));
    assert_eq!(data.records.unwrap().len(), 1);
    let request = only_request(&memory);
    assert_eq!(query(&request, "page"), Some("2"));
    assert_eq!(query(&request, "pageSize"), Some("50"));
    assert_eq!(query(&request, "level"), None);
}

#[tokio::test]
async fn logs_sends_typed_level_filter() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/log", 200, json!({"records": []}));

    client_for(&memory)
        .logs()
        .list(Paging::default(), Some(models::LogLevel::Warn))
        .await
        .unwrap();
    assert_eq!(query(&only_request(&memory), "level"), Some("warn"));
}

#[tokio::test]
async fn log_file_returns_exact_text() {
    let memory = memory();
    let body = "first\r\nsecond\n";
    memory.respond_with(
        Method::GET,
        "/api/v3/log/file/{filename}",
        Canned::text(200, body),
    );

    let mut text = Vec::new();
    client_for(&memory)
        .logs()
        .file("sonarr.txt")
        .write_to(&mut text)
        .await
        .unwrap();
    assert_eq!(text, body.as_bytes());
    assert_eq!(only_request(&memory).path, "/api/v3/log/file/sonarr.txt");
}

#[tokio::test]
async fn update_log_file_returns_exact_text() {
    let memory = memory();
    let body = "update started\r\nupdate complete\n";
    memory.respond_with(
        Method::GET,
        "/api/v3/log/file/update/{filename}",
        Canned::text(200, body),
    );

    let mut text = Vec::new();
    client_for(&memory)
        .logs()
        .update_file("sonarr.txt")
        .write_to(&mut text)
        .await
        .unwrap();
    assert_eq!(text, body.as_bytes());
    assert_eq!(
        only_request(&memory).path,
        "/api/v3/log/file/update/sonarr.txt"
    );
}

#[tokio::test]
async fn log_file_maps_not_found_to_api_error() {
    let memory = memory();
    memory.respond_with(Method::GET, "/api/v3/log/file/{filename}", empty(404));

    let err = client_for(&memory)
        .logs()
        .file("missing.txt")
        .write_to(&mut Vec::new())
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Api(ref api) if api.status() == 404));
    assert_eq!(only_request(&memory).path, "/api/v3/log/file/missing.txt");
}

#[tokio::test]
async fn series_bulk_edit_sends_only_requested_editor_fields_and_accepts_202() {
    let memory = memory();
    let mut the_wire = fixture("v3", "series");
    the_wire["id"] = 4.into();
    the_wire["monitored"] = false.into();
    let mut breaking_bad = fixture("v3", "series");
    breaking_bad["id"] = 9.into();
    breaking_bad["title"] = "Breaking Bad".into();
    breaking_bad["monitored"] = false.into();
    breaking_bad["tags"] = json!([7]);
    breaking_bad["path"] = "/tv/Breaking Bad".into();
    breaking_bad["tvdbId"] = 81189.into();
    // Sonarr answers 202 with the updated series.
    memory.respond(
        Method::PUT,
        "/api/v3/series/editor",
        202,
        json!([the_wire, breaking_bad]),
    );

    let editor = SeriesBulkEdit::new(
        Ids::new("ids", ids([4, 9])).unwrap(),
        TagEdit::new(Some(ids([3])), Some(models::ApplyTags::Remove)).unwrap(),
        SeriesEdits {
            monitored: Some(false),
            move_files: true,
            ..Default::default()
        },
    )
    .unwrap();
    let updated = client_for(&memory)
        .series()
        .bulk_edit(editor)
        .await
        .unwrap();
    assert_eq!(updated.len(), 2);
    assert_eq!(updated[0].id, Some(id(4)));
    assert_eq!(updated[0].title, Some("The Wire".to_string()));
    assert_eq!(updated[0].monitored, Some(false));
    assert_eq!(updated[1].id, Some(id(9)));
    assert_eq!(updated[1].tags, Some(ids([7])));
    assert_eq!(updated[1].tvdb_id, Some(81189));
    assert_eq!(
        only_request(&memory).body,
        RecordedBody::Json(json!({
            "seriesIds": [4, 9],
            "monitored": false,
            "tags": [3],
            "applyTags": "remove",
            "moveFiles": true
        }))
    );
}

/// A minimal series editor request for the empty-reply tests.
#[expect(
    clippy::unwrap_used,
    reason = "the series id literal is positive and the edit sets a field"
)]
fn monitor_series_4() -> SeriesBulkEdit {
    SeriesBulkEdit::new(
        Ids::new("ids", ids([4])).unwrap(),
        TagEdit::new(None, None).unwrap(),
        SeriesEdits {
            monitored: Some(true),
            ..Default::default()
        },
    )
    .unwrap()
}

/// Asserts the one request in `memory` was the editor PUT of
/// [`monitor_series_4`].
fn assert_monitor_series_4_sent(memory: &InMemory) {
    let request = only_request(memory);
    assert_eq!(request.path, "/api/v3/series/editor");
    assert_eq!(json_body(&request)["seriesIds"], json!([4]));
    assert_eq!(json_body(&request)["monitored"], json!(true));
}

#[tokio::test]
async fn series_bulk_edit_202_empty_array_is_an_empty_vec() {
    let memory = memory();
    memory.respond(Method::PUT, "/api/v3/series/editor", 202, json!([]));
    let updated = client_for(&memory)
        .series()
        .bulk_edit(monitor_series_4())
        .await
        .unwrap();
    assert_eq!(updated, [] as [models::SeriesResource; 0]);
    assert_monitor_series_4_sent(&memory);
}

#[tokio::test]
async fn series_bulk_edit_202_empty_body_is_an_empty_vec() {
    let memory = memory();
    memory.respond_with(Method::PUT, "/api/v3/series/editor", empty(202));
    let updated = client_for(&memory)
        .series()
        .bulk_edit(monitor_series_4())
        .await
        .unwrap();
    assert_eq!(updated, [] as [models::SeriesResource; 0]);
    assert_monitor_series_4_sent(&memory);
}

#[tokio::test]
async fn series_bulk_delete_sends_ids_and_requested_flags() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/series/editor", empty(200));

    let editor = SeriesBulkDelete::new(
        Ids::new("ids", ids([7, 8])).unwrap(),
        models::DeleteFiles::Yes,
        models::AddImportListExclusion::Yes,
    );
    client_for(&memory)
        .series()
        .bulk_delete(editor)
        .await
        .unwrap();
    assert_eq!(
        only_request(&memory).body,
        RecordedBody::Json(json!({
            "seriesIds": [7, 8],
            "deleteFiles": true,
            "addImportListExclusion": true
        }))
    );
}

#[tokio::test]
async fn tag_details_parses_all_reference_lists_including_restrictions() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/tag/detail",
        200,
        json!([fixture("v3", "tag_detail")]),
    );

    let details = client_for(&memory).tags().details().await.unwrap();
    assert_eq!(details.len(), 1);
    assert_eq!(details[0].series_ids, Some(ids([4, 9])));
    assert_eq!(details[0].restriction_ids, Some(ids([6, 7])));
    assert_eq!(details[0].auto_tag_ids, Some(ids([11])));
}

#[tokio::test]
async fn tag_detail_parses_one_tag_with_references() {
    let memory = memory();
    let mut answer = fixture("v3", "tag_detail");
    answer["restrictionIds"] = json!([6]);
    memory.respond(Method::GET, "/api/v3/tag/detail/{id}", 200, answer);

    let detail = client_for(&memory).tags().detail(id(3)).await.unwrap();
    assert_eq!(detail.id, Some(id(3)));
    assert_eq!(detail.series_ids, Some(ids([4, 9])));
    assert_eq!(detail.restriction_ids, Some(ids([6])));
    assert_eq!(only_request(&memory).path, "/api/v3/tag/detail/3");
}

#[tokio::test]
async fn tag_update_puts_id_and_label() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/tag/{id}",
        202,
        json!({"id": 3, "label": "renamed"}),
    );

    let updated = client_for(&memory)
        .tags()
        .update(models::TagResource {
            id: Some(id(3)),
            label: Some("renamed".to_string()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(updated.id, Some(id(3)));
    assert_eq!(updated.label, Some("renamed".to_string()));
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/tag/3");
    assert_eq!(
        request.body,
        RecordedBody::Json(json!({"id": 3, "label": "renamed"}))
    );
}
