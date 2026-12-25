//! The generic resource, settings, system, backup and log handles against the
//! in-memory transport.

use std::future::Future;

use serde_json::{Value, json};
use sonarr_core::client::providers::Indexer as IndexerProvider;
use sonarr_core::client::settings::{
    DownloadClient, ImportList, Indexer, MediaManagement, Naming, NamingExamplesQuery,
};
use sonarr_core::models::{self, ForceTest};
use sonarr_core::testing::{Canned, InMemory, Recorded, RecordedBody};
use sonarr_core::{Error, Method, SonarrClient};

use crate::common::{client_for, id, ids, memory, only_request};

/// The method and path of every request `memory` recorded, in order.
fn sent(memory: &InMemory) -> Vec<(Method, String)> {
    memory
        .requests()
        .into_iter()
        .map(|request| (request.method, request.path))
        .collect()
}

/// `(method, path)` pairs as [`sent`] returns them.
fn paths(expected: &[(Method, &str)]) -> Vec<(Method, String)> {
    expected
        .iter()
        .map(|(method, path)| (method.clone(), (*path).to_owned()))
        .collect()
}

/// `pairs` as owned query pairs.
fn query(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|&(key, value)| (key.to_owned(), value.to_owned()))
        .collect()
}

/// The recorded request to `path`.
#[expect(clippy::panic, reason = "a missing request fails the test")]
fn request_to(memory: &InMemory, path: &str) -> Recorded {
    memory
        .requests()
        .into_iter()
        .find(|request| request.path == path)
        .unwrap_or_else(|| panic!("no request to {path}"))
}

#[tokio::test]
async fn tags_list_get_create_update_and_delete_use_the_tag_routes() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/tag",
        200,
        json!([{"id": 1, "label": "a"}]),
    );
    memory.respond(
        Method::GET,
        "/api/v3/tag/{id}",
        200,
        json!({"id": 1, "label": "a"}),
    );
    memory.respond(
        Method::POST,
        "/api/v3/tag",
        201,
        json!({"id": 2, "label": "new"}),
    );
    memory.respond(
        Method::PUT,
        "/api/v3/tag/{id}",
        202,
        json!({"id": 2, "label": "renamed"}),
    );
    memory.respond(Method::DELETE, "/api/v3/tag/{id}", 200, json!({}));
    let client = client_for(&memory);
    let tags = client.tags();

    assert_eq!(tags.list().await.unwrap().len(), 1);
    assert_eq!(tags.get(id(1)).await.unwrap().label.as_deref(), Some("a"));
    let created = tags
        .create(models::TagResource {
            label: Some("new".to_owned()),
            ..Default::default()
        })
        .await
        .unwrap();
    let renamed = tags
        .update(models::TagResource {
            label: Some("renamed".to_owned()),
            ..created
        })
        .await
        .unwrap();
    assert_eq!(renamed.label.as_deref(), Some("renamed"));
    tags.delete(id(2)).await.unwrap();

    let bodies: Vec<_> = memory
        .requests()
        .into_iter()
        .map(|request| (request.method, request.path, request.body))
        .collect();
    assert_eq!(
        bodies,
        [
            (Method::GET, "/api/v3/tag".to_owned(), RecordedBody::None),
            (Method::GET, "/api/v3/tag/1".to_owned(), RecordedBody::None),
            (
                Method::POST,
                "/api/v3/tag".to_owned(),
                RecordedBody::Json(json!({"label": "new"}))
            ),
            (
                Method::PUT,
                "/api/v3/tag/2".to_owned(),
                RecordedBody::Json(json!({"id": 2, "label": "renamed"}))
            ),
            (
                Method::DELETE,
                "/api/v3/tag/2".to_owned(),
                RecordedBody::None
            ),
        ]
    );
}

#[tokio::test]
async fn an_update_without_an_id_is_refused_before_any_request() {
    let memory = memory();
    let error = client_for(&memory)
        .delay_profiles()
        .update(models::DelayProfileResource::default())
        .await
        .unwrap_err();
    assert!(
        matches!(&error, Error::InvalidInput { message, .. } if message.contains("delay profile")),
        "{error:?}"
    );
    assert_eq!(memory.requests(), []);
}

#[tokio::test]
async fn a_missing_resource_is_not_found_with_its_title() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/remotepathmapping/{id}",
        404,
        json!({}),
    );
    let error = client_for(&memory)
        .remote_path_mappings()
        .get(id(9))
        .await
        .unwrap_err();
    assert_eq!(
        sent(&memory),
        paths(&[(Method::GET, "/api/v3/remotepathmapping/9")])
    );
    assert!(
        matches!(&error, Error::NotFound { kind: "Remote path mapping", id, .. } if id == "9"),
        "{error:?}"
    );
}

#[tokio::test]
async fn each_crud_resource_lists_at_its_own_route() {
    let memory = memory();
    let routes = [
        "/api/v3/qualityprofile",
        "/api/v3/delayprofile",
        "/api/v3/releaseprofile",
        "/api/v3/rootfolder",
        "/api/v3/remotepathmapping",
        "/api/v3/customformat",
        "/api/v3/autotagging",
        "/api/v3/importlistexclusion",
    ];
    for route in routes {
        memory.respond(Method::GET, route, 200, json!([]));
    }
    let client = client_for(&memory);
    client.quality_profiles().list().await.unwrap();
    client.delay_profiles().list().await.unwrap();
    client.release_profiles().list().await.unwrap();
    client.root_folders().list().await.unwrap();
    client.remote_path_mappings().list().await.unwrap();
    client.custom_formats().list().await.unwrap();
    client.auto_tagging().list().await.unwrap();
    client.import_list_exclusions().list().await.unwrap();
    assert_eq!(
        sent(&memory),
        paths(&routes.map(|route| (Method::GET, route)))
    );
}

#[tokio::test]
async fn resource_extras_reach_their_routes() {
    let memory = memory();
    for (method, route, body) in [
        (Method::GET, "/api/v3/qualityprofile/schema", json!({})),
        (Method::GET, "/api/v3/customformat/schema", json!([])),
        (Method::GET, "/api/v3/autotagging/schema", json!([])),
        (Method::GET, "/api/v3/tag/detail", json!([])),
        (Method::GET, "/api/v3/tag/detail/{id}", json!({"id": 3})),
        (Method::PUT, "/api/v3/delayprofile/reorder/{id}", json!([])),
        (
            Method::GET,
            "/api/v3/importlistexclusion/paged",
            json!({"records": []}),
        ),
    ] {
        memory.respond(method, route, 200, body);
    }
    memory.respond_with(
        Method::DELETE,
        "/api/v3/importlistexclusion/bulk",
        Canned::text(200, ""),
    );
    let client = client_for(&memory);
    client.quality_profiles().schema().await.unwrap();
    client.custom_formats().schema().await.unwrap();
    client.auto_tagging().schema().await.unwrap();
    client.tags().details().await.unwrap();
    client.tags().detail(id(3)).await.unwrap();
    client
        .delay_profiles()
        .reorder(id(4), Some(id(2)))
        .await
        .unwrap();
    client
        .import_list_exclusions()
        .paged(sonarr_core::requests::Paging {
            page: Some(2),
            ..Default::default()
        })
        .await
        .unwrap();
    client
        .import_list_exclusions()
        .bulk_delete(vec![id(5), id(6)])
        .await
        .unwrap();

    assert_eq!(
        sent(&memory),
        paths(&[
            (Method::GET, "/api/v3/qualityprofile/schema"),
            (Method::GET, "/api/v3/customformat/schema"),
            (Method::GET, "/api/v3/autotagging/schema"),
            (Method::GET, "/api/v3/tag/detail"),
            (Method::GET, "/api/v3/tag/detail/3"),
            (Method::PUT, "/api/v3/delayprofile/reorder/4"),
            (Method::GET, "/api/v3/importlistexclusion/paged"),
            (Method::DELETE, "/api/v3/importlistexclusion/bulk"),
        ])
    );
    assert_eq!(
        request_to(&memory, "/api/v3/delayprofile/reorder/4").query,
        query(&[("after", "2")])
    );
    assert_eq!(
        request_to(&memory, "/api/v3/importlistexclusion/paged").query,
        query(&[("page", "2")])
    );
    assert_eq!(
        request_to(&memory, "/api/v3/importlistexclusion/bulk").body,
        RecordedBody::Json(json!({"ids": [5, 6]}))
    );
}

#[tokio::test]
async fn reference_lists_and_quality_definitions_reach_their_routes() {
    let memory = memory();
    for (method, route, status, body) in [
        (Method::GET, "/api/v3/languageprofile", 200, json!([])),
        (
            Method::GET,
            "/api/v3/languageprofile/{id}",
            200,
            json!({"id": 1}),
        ),
        (Method::GET, "/api/v3/language", 200, json!([])),
        (Method::GET, "/api/v3/indexerflag", 200, json!([])),
        (Method::GET, "/api/v3/qualitydefinition", 200, json!([])),
        (
            Method::GET,
            "/api/v3/qualitydefinition/{id}",
            200,
            json!({"id": 2}),
        ),
        (
            Method::PUT,
            "/api/v3/qualitydefinition/{id}",
            202,
            json!({"id": 2}),
        ),
        (
            Method::PUT,
            "/api/v3/qualitydefinition/update",
            202,
            json!([]),
        ),
        (
            Method::GET,
            "/api/v3/qualitydefinition/limits",
            200,
            json!({}),
        ),
    ] {
        memory.respond(method, route, status, body);
    }
    let client = client_for(&memory);
    client.language_profiles().list().await.unwrap();
    client.language_profiles().get(id(1)).await.unwrap();
    client.languages().list().await.unwrap();
    client.indexer_flags().list().await.unwrap();
    let definitions = client.quality_definitions();
    definitions.list().await.unwrap();
    let definition = definitions.get(id(2)).await.unwrap();
    definitions.update(definition).await.unwrap();
    definitions.bulk_update(Vec::new()).await.unwrap();
    definitions.limits().await.unwrap();

    assert_eq!(
        sent(&memory),
        paths(&[
            (Method::GET, "/api/v3/languageprofile"),
            (Method::GET, "/api/v3/languageprofile/1"),
            (Method::GET, "/api/v3/language"),
            (Method::GET, "/api/v3/indexerflag"),
            (Method::GET, "/api/v3/qualitydefinition"),
            (Method::GET, "/api/v3/qualitydefinition/2"),
            (Method::PUT, "/api/v3/qualitydefinition/2"),
            (Method::PUT, "/api/v3/qualitydefinition/update"),
            (Method::GET, "/api/v3/qualitydefinition/limits"),
        ])
    );
}

#[tokio::test]
async fn each_settings_section_reads_and_writes_its_singleton() {
    let memory = memory();
    let sections = [
        "naming",
        "mediamanagement",
        "indexer",
        "downloadclient",
        "importlist",
    ];
    for section in sections {
        memory.respond(
            Method::GET,
            &format!("/api/v3/config/{section}"),
            200,
            json!({"id": 1}),
        );
        memory.respond(
            Method::PUT,
            &format!("/api/v3/config/{section}/{{id}}"),
            202,
            json!({"id": 1}),
        );
    }
    let client = client_for(&memory);
    let naming = client.settings::<Naming>().get().await.unwrap();
    client.settings::<Naming>().update(naming).await.unwrap();
    let media = client.settings::<MediaManagement>().get().await.unwrap();
    client
        .settings::<MediaManagement>()
        .update(media)
        .await
        .unwrap();
    let indexer = client.settings::<Indexer>().get().await.unwrap();
    client.settings::<Indexer>().update(indexer).await.unwrap();
    let download = client.settings::<DownloadClient>().get().await.unwrap();
    client
        .settings::<DownloadClient>()
        .update(download)
        .await
        .unwrap();
    let import = client.settings::<ImportList>().get().await.unwrap();
    client
        .settings::<ImportList>()
        .update(import)
        .await
        .unwrap();

    let expected: Vec<_> = sections
        .iter()
        .flat_map(|section| {
            [
                (Method::GET, format!("/api/v3/config/{section}")),
                (Method::PUT, format!("/api/v3/config/{section}/1")),
            ]
        })
        .collect();
    assert_eq!(sent(&memory), expected);
}

#[tokio::test]
async fn a_settings_update_without_an_id_is_refused_before_any_request() {
    let memory = memory();
    let error = client_for(&memory)
        .settings::<MediaManagement>()
        .update(models::MediaManagementConfigResource::default())
        .await
        .unwrap_err();
    assert!(matches!(error, Error::InvalidInput { .. }), "{error:?}");
    assert_eq!(memory.requests(), []);
}

#[tokio::test]
async fn naming_examples_send_only_the_set_fields() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/config/naming/examples",
        200,
        json!({}),
    );
    client_for(&memory)
        .settings::<Naming>()
        .examples(NamingExamplesQuery {
            rename_episodes: Some(true),
            ..Default::default()
        })
        .await
        .unwrap();
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/config/naming/examples");
    assert_eq!(request.query, query(&[("renameEpisodes", "true")]));
}

#[tokio::test]
async fn system_operations_reach_their_routes() {
    let memory = memory();
    for (method, route, body) in [
        (
            Method::GET,
            "/api/v3/system/status",
            json!({"version": "4.0.0"}),
        ),
        (Method::GET, "/api/v3/health", json!([])),
        (Method::GET, "/api/v3/diskspace", json!([])),
        (Method::GET, "/api/v3/system/task", json!([])),
        (Method::GET, "/api/v3/system/task/{id}", json!({"id": 7})),
        (Method::GET, "/api/v3/update", json!([])),
        (Method::POST, "/api/v3/system/restart", json!({})),
        (Method::POST, "/api/v3/system/shutdown", json!({})),
    ] {
        memory.respond(method, route, 200, body);
    }
    let client = client_for(&memory);
    let system = client.system();
    assert_eq!(
        system.status().await.unwrap().version.as_deref(),
        Some("4.0.0")
    );
    system.health().await.unwrap();
    system.disk_space().await.unwrap();
    system.tasks().await.unwrap();
    system.task(id(7)).await.unwrap();
    system.updates().await.unwrap();
    system.restart().await.unwrap();
    system.shutdown().await.unwrap();

    assert_eq!(
        sent(&memory),
        paths(&[
            (Method::GET, "/api/v3/system/status"),
            (Method::GET, "/api/v3/health"),
            (Method::GET, "/api/v3/diskspace"),
            (Method::GET, "/api/v3/system/task"),
            (Method::GET, "/api/v3/system/task/7"),
            (Method::GET, "/api/v3/update"),
            (Method::POST, "/api/v3/system/restart"),
            (Method::POST, "/api/v3/system/shutdown"),
        ])
    );
}

#[tokio::test]
async fn server_info_reads_the_api_root_through_the_system_handle() {
    let memory = memory();
    memory.respond_with(
        Method::GET,
        "/api",
        Canned::json(200, &json!({"current": "v3", "deprecated": []}))
            .header("X-Application-Version", "4.0.15.2941"),
    );
    let client = client_for(&memory);
    let info = client.system().server_info().await.unwrap();
    assert_eq!(info.app_version.as_deref(), Some("4.0.15.2941"));
    assert_eq!(
        client.system().api_info().await.unwrap().current.as_deref(),
        Some("v3")
    );
    assert_eq!(
        sent(&memory),
        paths(&[(Method::GET, "/api"), (Method::GET, "/api")])
    );
}

#[tokio::test]
async fn backups_list_delete_restore_and_upload_reach_their_routes() {
    let memory = memory();
    for (method, route, body) in [
        (Method::GET, "/api/v3/system/backup", json!([])),
        (Method::DELETE, "/api/v3/system/backup/{id}", json!({})),
        (
            Method::POST,
            "/api/v3/system/backup/restore/{id}",
            json!({"restartRequired": true}),
        ),
        (
            Method::POST,
            "/api/v3/system/backup/restore/upload",
            json!({"restartRequired": true}),
        ),
    ] {
        memory.respond(method, route, 200, body);
    }
    let client = client_for(&memory);
    let backups = client.backups();
    backups.list().await.unwrap();
    backups.delete(id(3)).await.unwrap();
    backups.restore(id(3)).await.unwrap();
    backups
        .upload_restore(&b"archive"[..], "backup.zip")
        .await
        .unwrap();

    assert_eq!(
        sent(&memory),
        paths(&[
            (Method::GET, "/api/v3/system/backup"),
            (Method::DELETE, "/api/v3/system/backup/3"),
            (Method::POST, "/api/v3/system/backup/restore/3"),
            (Method::POST, "/api/v3/system/backup/restore/upload"),
        ])
    );
    assert_eq!(
        request_to(&memory, "/api/v3/system/backup/restore/upload").body,
        RecordedBody::Multipart {
            field: "restore".to_owned(),
            file_name: "backup.zip".to_owned(),
            bytes: b"archive".to_vec(),
        }
    );
}

#[tokio::test]
async fn log_files_stream_their_bytes_to_a_writer() {
    let memory = memory();
    memory.respond_with(
        Method::GET,
        "/api/v3/log/file/{filename}",
        Canned::text(200, "one\ntwo\n"),
    );
    memory.respond_with(
        Method::GET,
        "/api/v3/log/file/update/{filename}",
        Canned::text(200, "updated\n"),
    );
    memory.respond(Method::GET, "/api/v3/log/file", 200, json!([]));
    memory.respond(Method::GET, "/api/v3/log/file/update", 200, json!([]));
    let client = client_for(&memory);
    let logs = client.logs();
    let mut app = Vec::new();
    assert_eq!(logs.file("sonarr.txt").write_to(&mut app).await.unwrap(), 8);
    assert_eq!(app, b"one\ntwo\n");
    let mut update = Vec::new();
    logs.update_file("upgrade.txt")
        .write_to(&mut update)
        .await
        .unwrap();
    assert_eq!(update, b"updated\n");
    logs.files().await.unwrap();
    logs.update_files().await.unwrap();

    assert_eq!(
        sent(&memory),
        paths(&[
            (Method::GET, "/api/v3/log/file/sonarr.txt"),
            (Method::GET, "/api/v3/log/file/update/upgrade.txt"),
            (Method::GET, "/api/v3/log/file"),
            (Method::GET, "/api/v3/log/file/update"),
        ])
    );
}

#[tokio::test]
async fn log_entries_are_paged_and_filtered_by_level() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/log", 200, json!({"records": []}));
    client_for(&memory)
        .logs()
        .list(
            sonarr_core::requests::Paging {
                page: Some(1),
                ..Default::default()
            },
            Some(models::LogLevel::Warn),
        )
        .await
        .unwrap();
    let request = only_request(&memory);
    assert_eq!(request.path, "/api/v3/log");
    assert_eq!(request.query, query(&[("page", "1"), ("level", "warn")]));
}

/// Tests stored indexer 1 with `force`, answering the test with an empty
/// 200, and returns the test request.
#[expect(clippy::unwrap_used, reason = "a failed provider test fails the test")]
async fn provider_test(force: ForceTest) -> (bool, Recorded) {
    let memory = memory();
    let stored = json!({"id": 1, "name": "x"});
    memory.respond(Method::GET, "/api/v3/{kind}/{id}", 200, stored.clone());
    memory.respond_with(Method::POST, "/api/v3/{kind}/test", Canned::text(200, ""));
    let result = client_for(&memory)
        .providers::<IndexerProvider>()
        .test(id(1), force)
        .await
        .unwrap();
    assert_eq!(
        sent(&memory),
        paths(&[
            (Method::GET, "/api/v3/indexer/1"),
            (Method::POST, "/api/v3/indexer/test"),
        ])
    );
    let test = request_to(&memory, "/api/v3/indexer/test");
    assert_eq!(test.body, RecordedBody::Json(stored));
    (result.is_valid, test)
}

#[tokio::test]
async fn a_forced_provider_test_sends_force_test() {
    let (is_valid, request) = provider_test(ForceTest::Yes).await;
    assert!(is_valid);
    assert_eq!(request.query, query(&[("forceTest", "true")]));
}

#[tokio::test]
async fn an_unforced_provider_test_omits_force_test() {
    let (_, request) = provider_test(ForceTest::No).await;
    assert_eq!(request.query, query(&[]));
}

#[tokio::test]
async fn a_failed_test_all_other_than_400_is_an_api_error_even_with_a_results_body() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/{kind}/testall",
        500,
        json!([{"id": 1, "isValid": false, "validationFailures": []}]),
    );
    let error = client_for(&memory)
        .providers::<IndexerProvider>()
        .test_all()
        .await
        .unwrap_err();
    assert_eq!(
        sent(&memory),
        paths(&[(Method::POST, "/api/v3/indexer/testall")])
    );
    assert!(
        matches!(&error, Error::Api(api) if api.status() == 500),
        "{error:?}"
    );
}

/// Answers `DELETE {route}` with 200 and `body`, then runs `call`, which
/// must return `Ok(())` after one delete of `path`: a unit-returning delete
/// discards the body rather than decoding it as `()`.
#[expect(
    clippy::unwrap_used,
    reason = "a failed delete is the assertion failing"
)]
async fn delete_ignores_a_json_body<F, Fut>(
    route: &str,
    path: &str,
    body: Value,
    call: F,
) -> Recorded
where
    F: FnOnce(SonarrClient) -> Fut,
    Fut: Future<Output = Result<(), Error>>,
{
    let memory = memory();
    memory.respond(Method::DELETE, route, 200, body);
    call(client_for(&memory)).await.unwrap();
    let request = only_request(&memory);
    assert_eq!(
        (&request.method, request.path.as_str()),
        (&Method::DELETE, path)
    );
    request
}

#[tokio::test]
async fn root_folder_delete_ignores_a_successful_response_body() {
    delete_ignores_a_json_body(
        "/api/v3/rootfolder/{id}",
        "/api/v3/rootfolder/42",
        json!({}),
        |client| async move { client.root_folders().delete(id(42)).await },
    )
    .await;
}

#[tokio::test]
async fn quality_profile_delete_ignores_a_successful_response_body() {
    delete_ignores_a_json_body(
        "/api/v3/qualityprofile/{id}",
        "/api/v3/qualityprofile/42",
        json!({"id": 42}),
        |client| async move { client.quality_profiles().delete(id(42)).await },
    )
    .await;
}

#[tokio::test]
async fn delay_profile_delete_ignores_a_successful_response_body() {
    delete_ignores_a_json_body(
        "/api/v3/delayprofile/{id}",
        "/api/v3/delayprofile/42",
        json!({"id": 42}),
        |client| async move { client.delay_profiles().delete(id(42)).await },
    )
    .await;
}

#[tokio::test]
async fn release_profile_delete_ignores_a_successful_response_body() {
    delete_ignores_a_json_body(
        "/api/v3/releaseprofile/{id}",
        "/api/v3/releaseprofile/42",
        json!({"id": 42}),
        |client| async move { client.release_profiles().delete(id(42)).await },
    )
    .await;
}

#[tokio::test]
async fn custom_format_delete_ignores_a_successful_response_body() {
    delete_ignores_a_json_body(
        "/api/v3/customformat/{id}",
        "/api/v3/customformat/42",
        json!({"id": 42}),
        |client| async move { client.custom_formats().delete(id(42)).await },
    )
    .await;
}

#[tokio::test]
async fn custom_format_bulk_delete_ignores_a_successful_response_body() {
    let request = delete_ignores_a_json_body(
        "/api/v3/customformat/bulk",
        "/api/v3/customformat/bulk",
        json!({"ids": [1, 2]}),
        |client| async move { client.custom_formats().bulk_delete(ids([1, 2])).await },
    )
    .await;
    assert_eq!(request.body, RecordedBody::Json(json!({"ids": [1, 2]})));
}

/// Reorders delay profile 2 after `after` and returns the query it sent.
#[expect(clippy::unwrap_used, reason = "a failed reorder fails the test")]
async fn reorder(after: Option<i32>) -> Vec<(String, String)> {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/delayprofile/reorder/{id}",
        200,
        json!([]),
    );
    client_for(&memory)
        .delay_profiles()
        .reorder(id(2), after.map(id))
        .await
        .unwrap();
    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str(), request.body),
        (
            Method::PUT,
            "/api/v3/delayprofile/reorder/2",
            RecordedBody::None
        )
    );
    request.query
}

#[tokio::test]
async fn delay_profile_reorder_sends_after_when_given() {
    assert_eq!(reorder(Some(1)).await, query(&[("after", "1")]));
}

#[tokio::test]
async fn delay_profile_reorder_sends_no_after_when_none() {
    assert_eq!(reorder(None).await, query(&[]));
}
