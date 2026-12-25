//! Integration tests for [`Series::rename_preview`].
//!
//! [`Series::rename_preview`]: sonarr_core::client::Series::rename_preview

use serde_json::json;
use sonarr_core::testing::{InMemory, RecordedBody};
use sonarr_core::{Error, Method};

use crate::common::{client_for, fixture, id, linked, memory, only_request};

/// Checks the one request `memory` saw was a rename preview with `query`.
fn assert_previewed(memory: &InMemory, query: &[(&str, &str)]) {
    let request = only_request(memory);
    assert_eq!(
        (request.method, request.path.as_str(), request.body),
        (Method::GET, "/api/v3/rename", RecordedBody::None)
    );
    let expected: Vec<_> = query
        .iter()
        .map(|&(key, value)| (key.to_owned(), value.to_owned()))
        .collect();
    assert_eq!(request.query, expected);
}

#[tokio::test]
async fn series_rename_preview_sends_series_and_season_and_parses_rows() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/rename",
        200,
        fixture("v3", "rename_preview"),
    );

    let rows = client_for(&memory)
        .series()
        .rename_preview(id(7), Some(2))
        .await
        .unwrap();
    assert_previewed(&memory, &[("seriesId", "7"), ("seasonNumber", "2")]);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].series_id, Some(linked(7)));
    assert_eq!(rows[0].season_number, Some(2));
    assert_eq!(rows[0].episode_file_id, Some(linked(512)));
    assert_eq!(rows[0].episode_numbers, Some(vec![3, 4]));
    assert_eq!(
        rows[0].existing_path,
        Some("Season 02/The.Expanse.S02E03E04.720p.mkv".to_string())
    );
    assert_eq!(
        rows[0].new_path,
        Some("Season 02/The Expanse - S02E03-E04 - Static + Godspeed [HDTV-720p].mkv".to_string())
    );
    assert_eq!(rows[1].episode_numbers, Some(vec![5]));
}

#[tokio::test]
async fn series_rename_preview_omits_season_when_none() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/rename", 200, json!([]));

    let rows = client_for(&memory)
        .series()
        .rename_preview(id(7), None)
        .await
        .unwrap();
    assert_previewed(&memory, &[("seriesId", "7")]);
    assert_eq!(rows, [] as [sonarr_core::models::RenameEpisodeResource; 0]);
}

#[tokio::test]
async fn series_rename_preview_maps_unknown_series_to_api_404() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/rename",
        404,
        json!({"message": "NotFound"}),
    );

    let err = client_for(&memory)
        .series()
        .rename_preview(id(999), None)
        .await
        .unwrap_err();
    assert_previewed(&memory, &[("seriesId", "999")]);
    let Error::NotFound { kind, id, .. } = err else {
        panic!("expected Error::NotFound, got {err:?}");
    };
    assert_eq!(kind, "Series");
    assert_eq!(id, "999");
}
