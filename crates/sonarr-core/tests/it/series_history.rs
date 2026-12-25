//! Offline integration tests for series history and the paged-history episode
//! filter on [`SonarrClient`](sonarr_core::SonarrClient).

use crate::common::{client_for, fixture, id, linked, memory, only_request};
use sonarr_core::Method;
use sonarr_core::client::HistoryQuery;
use sonarr_core::models::EpisodeHistoryEventType;
use sonarr_core::requests::Paging;
use sonarr_core::testing::InMemory;

fn query(memory: &InMemory, path: &str) -> Vec<(String, String)> {
    let request = only_request(memory);
    assert_eq!((request.method, request.path.as_str()), (Method::GET, path));
    request.query
}

fn pairs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn history_record(id: i32, episode_id: i32, event_type: &str) -> serde_json::Value {
    let mut record = fixture("v3", "history_record");
    if let Some(fields) = record.as_object_mut() {
        fields.insert("id".to_owned(), id.into());
        fields.insert("episodeId".to_owned(), episode_id.into());
        fields.insert("eventType".to_owned(), event_type.into());
    }
    record
}

#[tokio::test]
async fn history_series_sends_every_filter_and_returns_all_records() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/history/series",
        200,
        serde_json::json!([
            history_record(101, 3001, "downloadFolderImported"),
            history_record(102, 3002, "downloadFolderImported"),
            history_record(103, 3003, "downloadFolderImported"),
        ]),
    );

    let records = client_for(&memory)
        .history()
        .for_series(
            id(12),
            Some(1),
            sonarr_core::client::HistoryFilter {
                event_type: Some(EpisodeHistoryEventType::DownloadFolderImported),
                include_series: Some(true),
                include_episode: Some(false),
            },
        )
        .await
        .unwrap();

    assert_eq!(
        query(&memory, "/api/v3/history/series"),
        pairs(&[
            ("seriesId", "12"),
            ("seasonNumber", "1"),
            ("eventType", "downloadFolderImported"),
            ("includeSeries", "true"),
            ("includeEpisode", "false"),
        ])
    );
    assert_eq!(
        records.iter().map(|r| r.id).collect::<Vec<_>>(),
        vec![Some(id(101)), Some(id(102)), Some(id(103))]
    );
    assert_eq!(
        records[0].event_type,
        Some(EpisodeHistoryEventType::DownloadFolderImported)
    );
    assert_eq!(records[2].episode_id, Some(linked(3003)));
}

#[tokio::test]
async fn history_series_omits_unset_filters() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/history/series",
        200,
        serde_json::json!([history_record(101, 3001, "grabbed")]),
    );

    let records = client_for(&memory)
        .history()
        .for_series(
            id(12),
            None,
            sonarr_core::client::HistoryFilter {
                event_type: None,
                include_series: None,
                include_episode: None,
            },
        )
        .await
        .unwrap();

    assert_eq!(
        query(&memory, "/api/v3/history/series"),
        pairs(&[("seriesId", "12")])
    );
    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0].event_type,
        Some(EpisodeHistoryEventType::Grabbed)
    );
}

#[expect(
    clippy::indexing_slicing,
    reason = "the fixture is a page holding one record"
)]
fn history_page(episode_id: i32) -> serde_json::Value {
    let mut page = fixture("v3", "history_page");
    page["records"][0]["episodeId"] = episode_id.into();
    page
}

#[tokio::test]
async fn history_sends_episode_id_when_set() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/history", 200, history_page(3001));

    let page = client_for(&memory)
        .history()
        .list(
            Paging::default(),
            HistoryQuery {
                episode_id: Some(id(3001)),
                ..HistoryQuery::default()
            },
        )
        .await
        .unwrap();

    let sent = query(&memory, "/api/v3/history");
    assert_eq!(
        sent.iter()
            .filter(|(k, _)| k == "episodeId")
            .collect::<Vec<_>>(),
        [&("episodeId".to_owned(), "3001".to_owned())]
    );
    let records = page.records.unwrap_or_default();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].episode_id, Some(linked(3001)));
}

#[tokio::test]
async fn history_omits_episode_id_when_unset() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/history", 200, history_page(3001));

    client_for(&memory)
        .history()
        .list(Paging::default(), HistoryQuery::default())
        .await
        .unwrap();

    let sent = query(&memory, "/api/v3/history");
    assert!(sent.iter().all(|(k, _)| k != "episodeId"), "{sent:?}");
}
