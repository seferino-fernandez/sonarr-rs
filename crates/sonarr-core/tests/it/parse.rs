//! Tests for [`Releases::parse`].
//!
//! [`Releases::parse`]: sonarr_core::client::Releases::parse

use crate::common::{client_for, fixture, id, memory, only_request};
use sonarr_core::testing::InMemory;
use sonarr_core::{Error, Method};

const TITLE: &str = "The.Expanse.S03E05.1080p.AMZN.WEB-DL.DDP5.1.H.264-NTb";

/// A full `ParseResource` for [`TITLE`]: parsed info, matched series and
/// episode, languages, custom formats and score.
fn full_parse_resource() -> serde_json::Value {
    fixture("v3", "parse")
}

/// `memory` with `GET /api/v3/parse` answering `body`.
fn parse_answering(body: serde_json::Value) -> InMemory {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/parse", 200, body);
    memory
}

/// Asserts `memory` saw one parse request with exactly `query`.
fn assert_parse_query(memory: &InMemory, query: &[(&str, &str)]) {
    let request = only_request(memory);
    assert_eq!(request.path, "/api/v3/parse");
    let expected: Vec<_> = query
        .iter()
        .map(|&(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
    assert_eq!(request.query, expected);
}

#[tokio::test]
async fn parse_sends_title_and_parses_full_resource() {
    let memory = parse_answering(full_parse_resource());

    let parsed = client_for(&memory)
        .releases()
        .parse(TITLE, None)
        .await
        .unwrap();

    assert_parse_query(&memory, &[("title", TITLE)]);
    assert_eq!(parsed.title, Some(TITLE.to_string()));
    let series = parsed.series.unwrap();
    assert_eq!(series.id, Some(id(12)));
    assert_eq!(series.title, Some("The Expanse".to_string()));
    let episodes = parsed.episodes.unwrap();
    assert_eq!(episodes.len(), 1);
    assert_eq!(episodes[0].id, Some(id(845)));
    assert_eq!(episodes[0].episode_number, Some(5));
    let info = parsed.parsed_episode_info.unwrap();
    assert_eq!(info.season_number, Some(3));
    assert_eq!(info.episode_numbers, Some(vec![5]));
    assert_eq!(info.release_group, Some("NTb".to_string()));
    let quality = info.quality.unwrap().quality.unwrap();
    assert_eq!(quality.name, Some("WEBDL-1080p".to_string()));
    let languages = parsed.languages.unwrap();
    assert_eq!(languages[0].name, Some("English".to_string()));
    let custom_formats = parsed.custom_formats.unwrap();
    assert_eq!(custom_formats[0].name, Some("WEB Tier 01".to_string()));
    assert_eq!(parsed.custom_format_score, Some(1700));
}

#[tokio::test]
async fn parse_forwards_path_when_given() {
    let memory = parse_answering(full_parse_resource());
    let file_path = "/downloads/complete/The.Expanse.S03E05.1080p.AMZN.WEB-DL.DDP5.1.H.264-NTb.mkv";

    let parsed = client_for(&memory)
        .releases()
        .parse(TITLE, Some(file_path))
        .await
        .unwrap();

    assert_parse_query(&memory, &[("title", TITLE), ("path", file_path)]);
    assert_eq!(parsed.series.unwrap().id, Some(id(12)));
    assert_eq!(parsed.custom_format_score, Some(1700));
}

#[tokio::test]
async fn parse_accepts_title_only_partial_result() {
    // Sonarr returns only the title when nothing in it parses.
    let unparsable = "Holiday Photos 2019";
    let memory = parse_answering(serde_json::json!({"title": unparsable}));

    let parsed = client_for(&memory)
        .releases()
        .parse(unparsable, None)
        .await
        .unwrap();

    assert_parse_query(&memory, &[("title", unparsable)]);
    assert_eq!(parsed.title, Some(unparsable.to_string()));
    assert!(parsed.parsed_episode_info.is_none());
    assert!(parsed.series.is_none());
    assert!(parsed.episodes.is_none());
    assert!(parsed.custom_format_score.is_none());
}

#[tokio::test]
async fn parse_accepts_parsed_info_without_series() {
    // Sonarr returns the title and parsed info when no library series matches.
    let memory = parse_answering(serde_json::json!({
        "title": TITLE,
        "parsedEpisodeInfo": full_parse_resource()["parsedEpisodeInfo"]
    }));

    let parsed = client_for(&memory)
        .releases()
        .parse(TITLE, None)
        .await
        .unwrap();

    assert_parse_query(&memory, &[("title", TITLE)]);
    assert!(parsed.series.is_none());
    assert!(parsed.episodes.is_none());
    let info = parsed.parsed_episode_info.unwrap();
    assert_eq!(info.series_title, Some("The Expanse".to_string()));
    assert_eq!(info.season_number, Some(3));
}

#[tokio::test]
async fn parse_blank_title_errors_before_request() {
    let memory = memory();
    let client = client_for(&memory);
    for blank in ["", "   ", "\t\n"] {
        let err = client
            .releases()
            .parse(blank, Some("/downloads/file.mkv"))
            .await
            .unwrap_err();
        let Error::InvalidInput { message, .. } = err else {
            panic!("expected Error::InvalidInput for {blank:?}, got {err:?}");
        };
        assert_eq!(message, "release title is blank; cannot parse it");
    }
    assert_eq!(memory.requests(), []);
}
