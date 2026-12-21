//! Tests for episode monitoring and season pass on [`SonarrClient`].

use crate::common::{client_for, fixture, id, ids, memory, only_request};
use sonarr_core::models::{
    MonitorTypes, MonitoringOptions, SeasonPassResource, SeasonPassSeriesResource, SeasonResource,
};
use sonarr_core::testing::{Canned, InMemory, RecordedBody};
use sonarr_core::{Error, Method};

/// A season pass that unmonitors series 12, monitoring only its season 2.
#[expect(
    clippy::unwrap_used,
    reason = "the season pass names one series with a positive id"
)]
fn season_pass(monitoring_options: Option<MonitoringOptions>) -> sonarr_core::requests::SeasonPass {
    sonarr_core::requests::SeasonPass::new(SeasonPassResource {
        series: Some(vec![SeasonPassSeriesResource {
            id: Some(id(12)),
            monitored: Some(false),
            seasons: Some(vec![
                SeasonResource {
                    season_number: Some(1),
                    monitored: Some(false),
                    ..SeasonResource::default()
                },
                SeasonResource {
                    season_number: Some(2),
                    monitored: Some(true),
                    ..SeasonResource::default()
                },
            ]),
            ..SeasonPassSeriesResource::default()
        }]),
        monitoring_options,
        ..SeasonPassResource::default()
    })
    .unwrap()
}

/// Asserts `memory` saw one `method` request to `path`, with no query and
/// exactly `body`.
fn assert_sent(memory: &InMemory, method: Method, path: &str, body: serde_json::Value) {
    let request = only_request(memory);
    assert_eq!((request.method, request.path.as_str()), (method, path));
    assert_eq!(request.query, []);
    assert_eq!(request.body, RecordedBody::Json(body));
}

#[tokio::test]
async fn episode_set_monitored_puts_ids_and_parses_updated_episodes() {
    let memory = memory();
    let first = fixture("v3", "episode");
    let mut second = first.clone();
    second["id"] = 102.into();
    second["tvdbId"] = 349_233.into();
    second["episodeNumber"] = 2.into();
    second["title"] = "The Second Case".into();
    second["absoluteEpisodeNumber"] = 2.into();
    memory.respond(
        Method::PUT,
        "/api/v3/episode/monitor",
        202,
        serde_json::json!([first, second]),
    );

    let episodes = client_for(&memory)
        .episodes()
        .set_monitored(ids([101, 102]), false)
        .await
        .unwrap();

    assert_sent(
        &memory,
        Method::PUT,
        "/api/v3/episode/monitor",
        serde_json::json!({"episodeIds": [101, 102], "monitored": false}),
    );
    assert_eq!(episodes.len(), 2);
    assert_eq!(episodes[0].id, Some(id(101)));
    assert_eq!(episodes[0].title, Some("Pilot".to_string()));
    assert_eq!(episodes[0].monitored, Some(false));
    assert_eq!(episodes[1].id, Some(id(102)));
    assert_eq!(episodes[1].episode_number, Some(2));
    assert_eq!(episodes[1].monitored, Some(false));
}

#[tokio::test]
async fn episode_set_monitored_treats_an_empty_body_as_no_episodes() {
    let memory = memory();
    memory.respond_with(
        Method::PUT,
        "/api/v3/episode/monitor",
        Canned::text(202, ""),
    );

    let episodes = client_for(&memory)
        .episodes()
        .set_monitored(ids([101]), true)
        .await
        .unwrap();

    assert_eq!(episodes, [] as [sonarr_core::models::EpisodeResource; 0]);
    assert_eq!(only_request(&memory).path, "/api/v3/episode/monitor");
}

#[tokio::test]
async fn season_pass_update_posts_series_and_seasons_without_monitoring_options() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/seasonpass",
        202,
        serde_json::json!({}),
    );

    client_for(&memory)
        .series()
        .season_pass(season_pass(None))
        .await
        .unwrap();

    assert_sent(
        &memory,
        Method::POST,
        "/api/v3/seasonpass",
        serde_json::json!({
            "series": [{
                "id": 12,
                "monitored": false,
                "seasons": [
                    {"seasonNumber": 1, "monitored": false},
                    {"seasonNumber": 2, "monitored": true}
                ]
            }]
        }),
    );
}

#[tokio::test]
async fn season_pass_update_sends_monitoring_options_when_set() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/seasonpass",
        202,
        serde_json::json!({}),
    );

    client_for(&memory)
        .series()
        .season_pass(season_pass(Some(MonitoringOptions {
            ignore_episodes_with_files: Some(true),
            monitor: Some(MonitorTypes::Future),
            ..MonitoringOptions::default()
        })))
        .await
        .unwrap();

    assert_sent(
        &memory,
        Method::POST,
        "/api/v3/seasonpass",
        serde_json::json!({
            "series": [{
                "id": 12,
                "monitored": false,
                "seasons": [
                    {"seasonNumber": 1, "monitored": false},
                    {"seasonNumber": 2, "monitored": true}
                ]
            }],
            "monitoringOptions": {
                "ignoreEpisodesWithFiles": true,
                "monitor": "future"
            }
        }),
    );
}

#[tokio::test]
async fn episode_set_monitored_maps_400_to_api_error() {
    let body = r#"[{"propertyName":"EpisodeIds","errorMessage":"'Episode Ids' must not be empty.","attemptedValue":[],"severity":"error","errorCode":"NotEmptyValidator"}]"#;
    let memory = memory();
    memory.respond_with(
        Method::PUT,
        "/api/v3/episode/monitor",
        Canned::text(400, body).header("Content-Type", "application/json"),
    );

    let err = client_for(&memory)
        .episodes()
        .set_monitored(ids([101]), true)
        .await
        .unwrap_err();

    let Error::Api(api) = err else {
        panic!("expected Error::Api 400, got {err:?}");
    };
    let (status, message) = (api.status(), api.message().to_owned());
    assert_eq!(status, 400);
    assert_eq!(message, body);
}

#[tokio::test]
async fn season_pass_update_maps_400_to_api_error() {
    let body = r#"{"type":"https://tools.ietf.org/html/rfc9110#section-15.5.1","title":"One or more validation errors occurred.","status":400,"errors":{"$.series[0].id":["The JSON value could not be converted to System.Int32. Path: $.series[0].id | LineNumber: 0 | BytePositionInLine: 18."]}}"#;
    let memory = memory();
    memory.respond_with(
        Method::POST,
        "/api/v3/seasonpass",
        Canned::text(400, body).header("Content-Type", "application/json"),
    );

    let err = client_for(&memory)
        .series()
        .season_pass(season_pass(None))
        .await
        .unwrap_err();

    let Error::Api(api) = err else {
        panic!("expected Error::Api 400, got {err:?}");
    };
    let (status, message) = (api.status(), api.message().to_owned());
    assert_eq!(status, 400);
    assert_eq!(message, body);
}
