//! Integration tests for manual import on
//! [`SonarrClient`](sonarr_core::SonarrClient): listing candidates,
//! reprocessing items, and queuing the `ManualImport` command.

use serde_json::{Value, json};
use sonarr_core::client::ManualImportQuery;
use sonarr_core::models::{
    ImportMode, Language, ManualImportFile, ManualImportReprocessResource, Quality, QualityModel,
    RejectionType, ReleaseType,
};
use sonarr_core::testing::{Canned, InMemory, RecordedBody};
use sonarr_core::{Error, Method};

use crate::common::{client_for, fixture, id, ids, memory, only_request};

/// A candidate as `GET /manualimport` returns it: a `series` object and
/// `episodes`, but no `seriesId` or `episodeIds`.
fn candidate() -> Value {
    fixture("v3", "manual_import_candidate")
}

/// The 201 body Sonarr returns for a queued `ManualImport` command.
fn queued_command() -> Value {
    fixture("v3", "command_manual_import_queued")
}

/// A file carrying only the fields the command requires.
fn minimal_file() -> ManualImportFile {
    ManualImportFile {
        path: Some("/downloads/Show.S01E01.1080p/Show.S01E01.1080p.mkv".to_string()),
        series_id: Some(id(12)),
        episode_ids: Some(ids([101])),
        ..ManualImportFile::default()
    }
}

/// Checks the one request `memory` saw went to `path` with `query`.
fn assert_query(memory: &InMemory, path: &str, query: &[(&str, &str)]) {
    let request = only_request(memory);
    assert_eq!(
        (request.method, request.path.as_str(), request.body),
        (Method::GET, path, RecordedBody::None)
    );
    let expected: Vec<_> = query
        .iter()
        .map(|&(key, value)| (key.to_owned(), value.to_owned()))
        .collect();
    assert_eq!(request.query, expected);
}

/// Checks the one request `memory` saw was a `POST` of `body` to `path`.
fn assert_posted(memory: &InMemory, path: &str, body: Value) {
    let request = only_request(memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::POST, path)
    );
    assert!(request.query.is_empty(), "{:?}", request.query);
    assert_eq!(request.body, RecordedBody::Json(body));
}

/// An `InMemory` answering `POST /api/v3/command` with a queued command.
fn command_endpoint() -> InMemory {
    let memory = memory();
    memory.respond(Method::POST, "/api/v3/command", 201, queued_command());
    memory
}

#[tokio::test]
async fn manual_imports_sends_every_filter_when_set_and_parses_candidates() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/manualimport",
        200,
        json!([candidate()]),
    );

    let candidates = client_for(&memory)
        .manual_import()
        .list(ManualImportQuery {
            folder: Some("/downloads/Show.S01E01.1080p".to_string()),
            download_id: Some("SABnzbd_nzo_abc123".to_string()),
            series_id: Some(id(12)),
            season_number: Some(1),
            filter_existing_files: Some(false),
        })
        .await
        .unwrap();

    assert_query(
        &memory,
        "/api/v3/manualimport",
        &[
            ("folder", "/downloads/Show.S01E01.1080p"),
            ("downloadId", "SABnzbd_nzo_abc123"),
            ("seriesId", "12"),
            ("seasonNumber", "1"),
            ("filterExistingFiles", "false"),
        ],
    );
    assert_eq!(candidates.len(), 1);
    let candidate = &candidates[0];
    assert_eq!(
        candidate.path,
        Some("/downloads/Show.S01E01.1080p/Show.S01E01.1080p.mkv".to_string())
    );
    assert_eq!(candidate.series.as_ref().unwrap().id, Some(id(12)));
    let episodes = candidate.episodes.clone().unwrap();
    assert_eq!(episodes[0].id, Some(id(101)));
    assert_eq!(candidate.release_group, Some("GRP".to_string()));
    assert_eq!(
        candidate.languages,
        Some(vec![Language {
            id: Some(1),
            name: Some("English".to_string()),
            ..Language::default()
        }])
    );
    assert_eq!(
        candidate
            .quality
            .as_ref()
            .unwrap()
            .quality
            .as_ref()
            .unwrap()
            .name,
        Some("WEBDL-1080p".to_string())
    );
    let rejections = candidate.rejections.clone().unwrap();
    assert_eq!(rejections.len(), 1);
    assert_eq!(
        rejections[0].reason,
        Some("Not an upgrade for existing episode file(s)".to_string())
    );
    assert_eq!(rejections[0].r#type, Some(RejectionType::Permanent));
}

#[tokio::test]
async fn manual_imports_omits_unset_filters() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/manualimport", 200, json!([]));

    let candidates = client_for(&memory)
        .manual_import()
        .list(ManualImportQuery::default())
        .await
        .unwrap();

    assert_query(&memory, "/api/v3/manualimport", &[]);
    assert_eq!(
        candidates,
        [] as [sonarr_core::models::ManualImportResource; 0]
    );
}

#[tokio::test]
async fn manual_import_reprocess_posts_the_items_and_returns_them_reevaluated() {
    let memory = memory();
    let sent = json!([{
        "id": 1,
        "path": "/downloads/Show.S01E01.1080p/Show.S01E01.1080p.mkv",
        "seriesId": 12,
        "seasonNumber": 1,
        "episodeIds": [101],
        "releaseGroup": "GRP2"
    }]);
    // Sonarr nulls `episodeIds` in favour of the full `episodes`.
    let reprocessed = json!([fixture("v3", "manual_import_reprocessed")]);
    memory.respond(Method::POST, "/api/v3/manualimport", 200, reprocessed);

    let items: Vec<ManualImportReprocessResource> = serde_json::from_value(sent.clone()).unwrap();
    let items = client_for(&memory)
        .manual_import()
        .reprocess(items)
        .await
        .unwrap();

    assert_posted(&memory, "/api/v3/manualimport", sent);
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!(item.series_id, Some(id(12)));
    assert_eq!(item.episode_ids, None, "explicit null reads as absent");
    assert_eq!(item.episodes.clone().unwrap()[0].id, Some(id(101)));
    assert_eq!(item.release_type, Some(ReleaseType::SingleEpisode));
    let rejections = item.rejections.clone().unwrap();
    assert_eq!(
        rejections[0].reason,
        Some("Episode file already imported".to_string())
    );
}

#[tokio::test]
async fn manual_import_run_posts_the_manual_import_command_with_only_set_fields() {
    let memory = command_endpoint();

    let command = client_for(&memory)
        .manual_import()
        .run(vec![minimal_file()], ImportMode::Move)
        .await
        .unwrap();

    // The whole document is compared, so an unset optional field or a stray
    // default fails it.
    assert_posted(
        &memory,
        "/api/v3/command",
        json!({
            "name": "ManualImport",
            "files": [{
                "path": "/downloads/Show.S01E01.1080p/Show.S01E01.1080p.mkv",
                "seriesId": 12,
                "episodeIds": [101]
            }],
            "importMode": "move"
        }),
    );
    assert_eq!(command.id, Some(id(51)));
    assert_eq!(command.name, Some("ManualImport".to_string()));
    assert_eq!(command.command_name, Some("Manual Import".to_string()));
}

#[tokio::test]
async fn manual_import_run_sends_the_optional_fields_that_are_set() {
    let memory = command_endpoint();

    let file = ManualImportFile {
        path: Some("/downloads/Show.S01E01E02.1080p/Show.S01E01E02.1080p.mkv".to_string()),
        folder_name: Some("Show.S01E01E02.1080p".to_string()),
        series_id: Some(id(12)),
        episode_ids: Some(ids([101, 102])),
        episode_file_id: Some(id(7)),
        quality: Some(QualityModel {
            quality: Some(Quality {
                id: Some(3),
                name: Some("WEBDL-1080p".to_string()),
                ..Quality::default()
            }),
            ..QualityModel::default()
        }),
        languages: Some(vec![Language {
            id: Some(1),
            name: Some("English".to_string()),
            ..Language::default()
        }]),
        release_group: Some("GRP".to_string()),
        indexer_flags: Some(8),
        release_type: Some(ReleaseType::MultiEpisode),
        download_id: Some("SABnzbd_nzo_abc123".to_string()),
        ..ManualImportFile::default()
    };
    let command = client_for(&memory)
        .manual_import()
        .run(vec![file], ImportMode::Copy)
        .await
        .unwrap();

    assert_posted(
        &memory,
        "/api/v3/command",
        json!({
            "name": "ManualImport",
            "files": [{
                "path": "/downloads/Show.S01E01E02.1080p/Show.S01E01E02.1080p.mkv",
                "folderName": "Show.S01E01E02.1080p",
                "seriesId": 12,
                "episodeIds": [101, 102],
                "episodeFileId": 7,
                "quality": { "quality": { "id": 3, "name": "WEBDL-1080p" } },
                "languages": [{ "id": 1, "name": "English" }],
                "releaseGroup": "GRP",
                "indexerFlags": 8,
                "releaseType": "multiEpisode",
                "downloadId": "SABnzbd_nzo_abc123"
            }],
            "importMode": "copy"
        }),
    );
    assert_eq!(command.id, Some(id(51)));
}

#[tokio::test]
async fn manual_import_run_never_posts_to_the_reprocess_endpoint() {
    let memory = command_endpoint();
    memory.respond(Method::POST, "/api/v3/manualimport", 200, json!([]));

    client_for(&memory)
        .manual_import()
        .run(vec![minimal_file()], ImportMode::Auto)
        .await
        .unwrap();

    let request = only_request(&memory);
    assert_eq!(
        (request.method, request.path.as_str()),
        (Method::POST, "/api/v3/command")
    );
}

#[tokio::test]
async fn manual_import_run_rejects_invalid_files_before_any_request() {
    let memory = command_endpoint();
    let client = client_for(&memory);

    let cases: Vec<(Vec<ManualImportFile>, &str)> = vec![
        (Vec::new(), "manual import needs at least one file"),
        (
            vec![ManualImportFile {
                path: None,
                ..minimal_file()
            }],
            "manual import file 0 has no path",
        ),
        (
            vec![ManualImportFile {
                path: Some(String::new()),
                ..minimal_file()
            }],
            "manual import file 0 has no path",
        ),
        (
            vec![
                minimal_file(),
                ManualImportFile {
                    series_id: None,
                    ..minimal_file()
                },
            ],
            "manual import file 1 (/downloads/Show.S01E01.1080p/Show.S01E01.1080p.mkv) has no series id",
        ),
        (
            vec![ManualImportFile {
                episode_ids: None,
                ..minimal_file()
            }],
            "manual import file 0 (/downloads/Show.S01E01.1080p/Show.S01E01.1080p.mkv) has no episode ids",
        ),
        (
            vec![ManualImportFile {
                episode_ids: Some(Vec::new()),
                ..minimal_file()
            }],
            "manual import file 0 (/downloads/Show.S01E01.1080p/Show.S01E01.1080p.mkv) has no episode ids",
        ),
    ];
    for (files, expected) in cases {
        match client.manual_import().run(files, ImportMode::Move).await {
            Err(Error::InvalidInput { message, .. }) => {
                assert_eq!(message, expected);
            }
            other => panic!("expected Error::InvalidInput ({expected}), got {other:?}"),
        }
    }

    assert_eq!(memory.requests(), []);
}

#[tokio::test]
async fn a_mapped_candidate_runs_with_its_series_and_episode_ids() {
    let memory = command_endpoint();

    let file = ManualImportFile::from_item(candidate()).unwrap();
    client_for(&memory)
        .manual_import()
        .run(vec![file], ImportMode::Auto)
        .await
        .unwrap();

    assert_posted(
        &memory,
        "/api/v3/command",
        json!({
            "name": "ManualImport",
            "files": [{
                "path": "/downloads/Show.S01E01.1080p/Show.S01E01.1080p.mkv",
                "folderName": "Show.S01E01.1080p",
                "seriesId": 12,
                "episodeIds": [101],
                "quality": { "quality": { "id": 3, "name": "WEBDL-1080p", "source": "web", "resolution": 1080 }, "revision": { "version": 1, "real": 0, "isRepack": false } },
                "languages": [{ "id": 1, "name": "English" }],
                "releaseGroup": "GRP",
                "indexerFlags": 0,
                "releaseType": "singleEpisode",
                "downloadId": "SABnzbd_nzo_abc123"
            }],
            "importMode": "auto"
        }),
    );
}

#[tokio::test]
async fn manual_import_reprocess_maps_400_to_api_error() {
    let memory = memory();
    let body = r#"{"type":"https://tools.ietf.org/html/rfc9110#section-15.5.1","title":"One or more validation errors occurred.","status":400}"#;
    memory.respond_with(
        Method::POST,
        "/api/v3/manualimport",
        Canned::text(400, body),
    );

    let err = client_for(&memory)
        .manual_import()
        .reprocess(vec![ManualImportReprocessResource::default()])
        .await
        .unwrap_err();

    let Error::Api(api) = err else {
        panic!("expected Error::Api 400, got {err:?}");
    };
    assert_eq!((api.status(), api.message()), (400, body));
}
