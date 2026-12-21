//! Offline integration tests for query-parameter pass-through on the list,
//! get, update and delete [`SonarrClient`] wrappers.
//!
//! Each wrapper gets a "set" test asserting every parameter reaches the wire
//! (lists with all their values) and an "absent" test asserting none of them
//! is sent when the caller leaves it unset.

use crate::common::{client_for, id, ids};
use sonarr_core::client::BlocklistQuery;
use sonarr_core::client::CalendarQuery;
use sonarr_core::client::EpisodeFileQuery;
use sonarr_core::client::EpisodeQuery;
use sonarr_core::client::HistoryQuery;
use sonarr_core::client::QueueQuery;
use sonarr_core::client::WantedCutoffQuery;
use sonarr_core::client::WantedMissingQuery;
use sonarr_core::client::settings::NamingExamplesQuery;
use sonarr_core::models::{DownloadProtocol, EpisodeHistoryEventType, QueueStatus};
use sonarr_core::requests::Paging;
use sonarr_core::testing::{Canned, InMemory, Recorded};
use sonarr_core::{Error, Method, SonarrClient, models};

/// One request a test expects: its method and path, the query values it
/// must carry and the query keys it must not.
struct Expected {
    method: Method,
    path: &'static str,
    sends: Vec<(&'static str, Vec<String>)>,
    omits: Vec<&'static str>,
}

impl Expected {
    /// Also expects the query to carry `key` exactly `values`.
    fn and_sends(mut self, key: &'static str, values: &[&str]) -> Self {
        self.sends.push((key, owned(values)));
        self
    }

    /// The route template `path` is answered by: numeric segments are ids.
    fn route(&self) -> String {
        self.path
            .split('/')
            .map(|segment| {
                if !segment.is_empty() && segment.bytes().all(|b| b.is_ascii_digit()) {
                    "{id}"
                } else {
                    segment
                }
            })
            .collect::<Vec<_>>()
            .join("/")
    }

    fn assert_matches(&self, request: &Recorded) {
        assert_eq!(
            (&request.method, request.path.as_str()),
            (&self.method, self.path)
        );
        for (key, values) in &self.sends {
            assert_eq!(&values_of(request, key), values, "{key} in {request:?}");
        }
        for key in &self.omits {
            assert!(values_of(request, key).is_empty(), "{key} in {request:?}");
        }
    }
}

fn owned(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

/// Every value sent for `key`, in order.
fn values_of(request: &Recorded, key: &str) -> Vec<String> {
    request
        .query
        .iter()
        .filter(|(sent, _)| sent == key)
        .map(|(_, value)| value.clone())
        .collect()
}

/// Expects `method path` with each `(key, values)` carried exactly: one
/// repeated key per value, and no other occurrence of `key`.
fn sends(method: Method, path: &'static str, params: &[(&'static str, &[&str])]) -> Expected {
    Expected {
        method,
        path,
        sends: params
            .iter()
            .map(|(key, values)| (*key, owned(values)))
            .collect(),
        omits: Vec::new(),
    }
}

/// Expects `method path` with none of `keys` in its query.
fn omits(method: Method, path: &'static str, keys: &[&'static str]) -> Expected {
    Expected {
        method,
        path,
        sends: Vec::new(),
        omits: keys.to_vec(),
    }
}

/// An in-memory server that answers the requests a test expects and, when
/// dropped, asserts the client sent exactly those, in order.
#[derive(Default)]
struct Wire {
    memory: InMemory,
    expected: Vec<Expected>,
}

impl Wire {
    fn client(&self) -> SonarrClient {
        client_for(&self.memory)
    }

    /// Expects `expected` once, answered with 200 and `body`.
    fn mount(&mut self, expected: Expected, body: serde_json::Value) {
        self.memory
            .respond(expected.method.clone(), &expected.route(), 200, body);
        self.expected.push(expected);
    }

    /// Expects `expected` once, answered with `canned`.
    fn answer(&mut self, expected: Expected, canned: Canned) {
        self.memory
            .respond_with(expected.method.clone(), &expected.route(), canned);
        self.expected.push(expected);
    }
}

impl Drop for Wire {
    fn drop(&mut self) {
        // A test already failing must report its own panic, not this one.
        if std::thread::panicking() {
            return;
        }
        let requests = self.memory.requests();
        assert_eq!(requests.len(), self.expected.len(), "{requests:#?}");
        for (expected, request) in self.expected.iter().zip(&requests) {
            expected.assert_matches(request);
        }
    }
}

/// An empty paging resource, as the paged activity endpoints return it.
fn empty_page() -> serde_json::Value {
    serde_json::json!({"page": 1, "pageSize": 20, "totalRecords": 0, "records": []})
}

fn series(id: i32) -> serde_json::Value {
    serde_json::json!({"id": id, "title": "The Wire", "tvdbId": 79126})
}

// ----- series -----------------------------------------------------------

#[tokio::test]
async fn series_list_sends_tvdb_id_and_season_images_when_set() {
    let mut wire = Wire::default();
    let mock = sends(
        Method::GET,
        "/api/v3/series",
        &[("tvdbId", &["79126"]), ("includeSeasonImages", &["true"])],
    );
    wire.mount(mock, serde_json::json!([series(1)]));

    let list = wire
        .client()
        .series()
        .list(Some(79126), Some(true))
        .await
        .unwrap();
    assert_eq!(list.len(), 1);
}

#[tokio::test]
async fn series_list_omits_unset_params() {
    let mut wire = Wire::default();
    let mock = omits(
        Method::GET,
        "/api/v3/series",
        &["tvdbId", "includeSeasonImages"],
    );
    wire.mount(mock, serde_json::json!([]));

    wire.client().series().list(None, None).await.unwrap();
}

#[tokio::test]
async fn series_get_sends_season_images_when_set() {
    let mut wire = Wire::default();
    let mock = sends(
        Method::GET,
        "/api/v3/series/1",
        &[("includeSeasonImages", &["false"])],
    );
    wire.mount(mock, series(1));

    wire.client()
        .series()
        .get_with(id(1), Some(false))
        .await
        .unwrap();
}

#[tokio::test]
async fn series_get_omits_season_images_when_unset() {
    let mut wire = Wire::default();
    let mock = omits(Method::GET, "/api/v3/series/1", &["includeSeasonImages"]);
    wire.mount(mock, series(1));

    wire.client().series().get(id(1)).await.unwrap();
}

#[tokio::test]
async fn series_update_sends_move_files_when_set() {
    let mut wire = Wire::default();
    let mock = sends(Method::PUT, "/api/v3/series/1", &[("moveFiles", &["true"])]);
    wire.mount(mock, series(1));

    let resource: models::SeriesResource = serde_json::from_value(series(1)).unwrap();
    wire.client()
        .series()
        .update(id(1), resource, Some(true))
        .await
        .unwrap();
}

#[tokio::test]
async fn series_update_omits_move_files_when_unset() {
    let mut wire = Wire::default();
    let mock = omits(Method::PUT, "/api/v3/series/1", &["moveFiles"]);
    wire.mount(mock, series(1));

    let resource: models::SeriesResource = serde_json::from_value(series(1)).unwrap();
    wire.client()
        .series()
        .update(id(1), resource, None)
        .await
        .unwrap();
}

#[tokio::test]
async fn series_delete_sends_import_list_exclusion_when_set() {
    let mut wire = Wire::default();
    let mock = sends(
        Method::DELETE,
        "/api/v3/series/3",
        &[
            ("deleteFiles", &["false"]),
            ("addImportListExclusion", &["true"]),
        ],
    );
    wire.mount(mock, serde_json::json!({}));

    wire.client()
        .series()
        .delete(
            id(3),
            models::DeleteFiles::No,
            models::AddImportListExclusion::Yes,
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn series_delete_omits_import_list_exclusion_when_unset() {
    let mut wire = Wire::default();
    let mock = omits(
        Method::DELETE,
        "/api/v3/series/3",
        &["addImportListExclusion"],
    );
    wire.mount(mock, serde_json::json!({}));

    wire.client()
        .series()
        .delete(
            id(3),
            models::DeleteFiles::No,
            models::AddImportListExclusion::No,
        )
        .await
        .unwrap();
}

// ----- episodes and episode files ---------------------------------------

const EPISODE_KEYS: [&str; 7] = [
    "seriesId",
    "seasonNumber",
    "episodeIds",
    "episodeFileId",
    "includeSeries",
    "includeEpisodeFile",
    "includeImages",
];

#[tokio::test]
async fn episode_list_sends_every_param_when_set() {
    let mut wire = Wire::default();
    let mock = sends(
        Method::GET,
        "/api/v3/episode",
        &[
            ("seriesId", &["5"]),
            ("seasonNumber", &["2"]),
            ("episodeIds", &["11", "12", "13"]),
            ("episodeFileId", &["40"]),
            ("includeSeries", &["true"]),
            ("includeEpisodeFile", &["false"]),
            ("includeImages", &["true"]),
        ],
    );
    wire.mount(mock, serde_json::json!([]));

    wire.client()
        .episodes()
        .list(EpisodeQuery {
            series_id: Some(id(5)),
            season_number: Some(2),
            episode_ids: ids([11, 12, 13]),
            episode_file_id: Some(id(40)),
            include_series: Some(true),
            include_episode_file: Some(false),
            include_images: Some(true),
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn episode_list_omits_unset_params() {
    let mut wire = Wire::default();
    let keys: Vec<&str> = EPISODE_KEYS
        .iter()
        .copied()
        .filter(|k| *k != "episodeIds")
        .collect();
    let mock = omits(Method::GET, "/api/v3/episode", &keys).and_sends("episodeIds", &["7"]);
    wire.mount(mock, serde_json::json!([]));

    wire.client()
        .episodes()
        .list(EpisodeQuery {
            episode_ids: ids([7]),
            ..EpisodeQuery::default()
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn episode_list_without_a_filter_passes_sonarrs_400_through() {
    let mut wire = Wire::default();
    wire.answer(
        omits(Method::GET, "/api/v3/episode", &EPISODE_KEYS),
        Canned::text(400, "seriesId or episodeIds must be provided"),
    );

    let err = wire
        .client()
        .episodes()
        .list(EpisodeQuery::default())
        .await
        .unwrap_err();
    let Error::Api(api) = err else {
        panic!("expected Error::Api, got {err:?}");
    };
    let (status, message) = (api.status(), api.message().to_owned());
    assert_eq!(status, 400);
    assert!(message.contains("seriesId or episodeIds"), "{message}");
}

#[tokio::test]
async fn episode_file_list_sends_every_param_when_set() {
    let mut wire = Wire::default();
    let mock = sends(
        Method::GET,
        "/api/v3/episodefile",
        &[("seriesId", &["5"]), ("episodeFileIds", &["101", "102"])],
    );
    wire.mount(mock, serde_json::json!([]));

    wire.client()
        .episode_files()
        .list(EpisodeFileQuery {
            series_id: Some(id(5)),
            episode_file_ids: ids([101, 102]),
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn episode_file_list_omits_unset_params() {
    let mut wire = Wire::default();
    let mock = omits(Method::GET, "/api/v3/episodefile", &["episodeFileIds"])
        .and_sends("seriesId", &["5"]);
    wire.mount(mock, serde_json::json!([]));

    wire.client()
        .episode_files()
        .list(EpisodeFileQuery {
            series_id: Some(id(5)),
            ..EpisodeFileQuery::default()
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn episode_file_list_without_a_filter_passes_sonarrs_400_through() {
    let mut wire = Wire::default();
    wire.answer(
        omits(
            Method::GET,
            "/api/v3/episodefile",
            &["seriesId", "episodeFileIds"],
        ),
        Canned::text(400, "seriesId must be provided"),
    );

    let err = wire
        .client()
        .episode_files()
        .list(EpisodeFileQuery::default())
        .await
        .unwrap_err();
    assert!(
        matches!(err, Error::Api(ref api) if api.status() == 400),
        "{err:?}"
    );
}

// ----- calendar ---------------------------------------------------------

#[tokio::test]
async fn calendar_sends_every_param_when_set() {
    let mut wire = Wire::default();
    let mock = sends(
        Method::GET,
        "/api/v3/calendar",
        &[
            ("start", &["2026-06-24T00:00:00+00:00"]),
            ("end", &["2026-07-01T00:00:00+00:00"]),
            ("unmonitored", &["true"]),
            ("includeSeries", &["false"]),
            ("includeEpisodeFile", &["true"]),
            ("includeEpisodeImages", &["true"]),
            ("tags", &["3"]),
        ],
    );
    wire.mount(mock, serde_json::json!([]));

    wire.client()
        .calendar()
        .list(CalendarQuery {
            start: Some("2026-06-24T00:00:00Z".parse::<jiff::Timestamp>().unwrap()),
            end: Some("2026-07-01T00:00:00Z".parse::<jiff::Timestamp>().unwrap()),
            unmonitored: Some(true),
            include_series: Some(false),
            include_episode_file: Some(true),
            include_episode_images: Some(true),
            tags: vec!["3".to_string()],
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn calendar_joins_tags_into_one_value() {
    let mut wire = Wire::default();
    let mock = sends(Method::GET, "/api/v3/calendar", &[("tags", &["1,anime"])]);
    wire.mount(mock, serde_json::json!([]));

    wire.client()
        .calendar()
        .list(CalendarQuery {
            tags: vec!["1".to_string(), "anime".to_string()],
            ..CalendarQuery::default()
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn calendar_omits_unset_params() {
    let mut wire = Wire::default();
    let mock = omits(
        Method::GET,
        "/api/v3/calendar",
        &[
            "start",
            "end",
            "unmonitored",
            "includeSeries",
            "includeEpisodeFile",
            "includeEpisodeImages",
            "tags",
        ],
    );
    wire.mount(mock, serde_json::json!([]));

    wire.client()
        .calendar()
        .list(CalendarQuery::default())
        .await
        .unwrap();
}

// ----- queue ------------------------------------------------------------

#[tokio::test]
async fn queue_sends_every_param_when_set() {
    let mut wire = Wire::default();
    let mock = sends(
        Method::GET,
        "/api/v3/queue",
        &[
            ("seriesIds", &["1", "2"]),
            ("includeUnknownSeriesItems", &["true"]),
            ("includeSeries", &["false"]),
            ("includeEpisode", &["true"]),
            ("protocol", &["torrent"]),
            ("languages", &["1", "2"]),
            ("quality", &["3", "4"]),
            ("status", &["downloading", "paused"]),
        ],
    );
    wire.mount(mock, empty_page());

    wire.client()
        .queue()
        .list(
            Paging::default(),
            QueueQuery {
                series_ids: ids([1, 2]),
                include_unknown_series_items: Some(true),
                include_series: Some(false),
                include_episode: Some(true),
                protocol: Some(DownloadProtocol::Torrent),
                languages: vec![1, 2],
                quality: vec![3, 4],
                status: vec![QueueStatus::Downloading, QueueStatus::Paused],
            },
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn queue_omits_unset_params() {
    let mut wire = Wire::default();
    let mock = omits(
        Method::GET,
        "/api/v3/queue",
        &[
            "seriesIds",
            "includeUnknownSeriesItems",
            "includeSeries",
            "includeEpisode",
            "protocol",
            "languages",
            "quality",
            "status",
        ],
    );
    wire.mount(mock, empty_page());

    wire.client()
        .queue()
        .list(Paging::default(), QueueQuery::default())
        .await
        .unwrap();
}

// ----- history ----------------------------------------------------------

#[tokio::test]
async fn history_sends_every_param_when_set() {
    let mut wire = Wire::default();
    let mock = sends(
        Method::GET,
        "/api/v3/history",
        &[
            ("seriesIds", &["1", "2"]),
            ("episodeId", &["3001"]),
            ("includeSeries", &["false"]),
            ("includeEpisode", &["true"]),
            ("eventType", &["1", "3", "7"]),
            ("downloadId", &["abc123"]),
            ("languages", &["1"]),
            ("quality", &["6", "7"]),
        ],
    );
    wire.mount(mock, empty_page());

    wire.client()
        .history()
        .list(
            Paging::default(),
            HistoryQuery {
                series_ids: ids([1, 2]),
                episode_id: Some(id(3001)),
                include_series: Some(false),
                include_episode: Some(true),
                event_types: vec![
                    EpisodeHistoryEventType::Grabbed,
                    EpisodeHistoryEventType::DownloadFolderImported,
                    EpisodeHistoryEventType::DownloadIgnored,
                ],
                download_id: Some("abc123".to_string()),
                languages: vec![1],
                quality: vec![6, 7],
            },
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn history_omits_unset_params() {
    let mut wire = Wire::default();
    let mock = omits(
        Method::GET,
        "/api/v3/history",
        &[
            "seriesIds",
            "episodeId",
            "includeSeries",
            "includeEpisode",
            "eventType",
            "downloadId",
            "languages",
            "quality",
        ],
    );
    wire.mount(mock, empty_page());

    wire.client()
        .history()
        .list(Paging::default(), HistoryQuery::default())
        .await
        .unwrap();
}

#[tokio::test]
async fn history_rejects_unrecognized_event_type_before_any_request() {
    let wire = Wire::default();

    let err = wire
        .client()
        .history()
        .list(
            Paging::default(),
            HistoryQuery {
                event_types: vec![
                    EpisodeHistoryEventType::Grabbed,
                    EpisodeHistoryEventType::Other("futureEvent".to_string()),
                ],
                ..HistoryQuery::default()
            },
        )
        .await
        .unwrap_err();
    let Error::InvalidInput { message, .. } = err else {
        panic!("expected Error::InvalidInput, got {err:?}");
    };
    assert!(message.contains("futureEvent"), "{message}");
}

// ----- blocklist --------------------------------------------------------

#[tokio::test]
async fn blocklist_sends_every_param_when_set() {
    let mut wire = Wire::default();
    let mock = sends(
        Method::GET,
        "/api/v3/blocklist",
        &[
            ("seriesIds", &["4", "5"]),
            ("protocols", &["usenet", "torrent"]),
        ],
    );
    wire.mount(mock, empty_page());

    wire.client()
        .blocklist()
        .list(
            Paging::default(),
            BlocklistQuery {
                series_ids: ids([4, 5]),
                protocols: vec![DownloadProtocol::Usenet, DownloadProtocol::Torrent],
            },
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn blocklist_omits_unset_params() {
    let mut wire = Wire::default();
    let mock = omits(
        Method::GET,
        "/api/v3/blocklist",
        &["seriesIds", "protocols"],
    );
    wire.mount(mock, empty_page());

    wire.client()
        .blocklist()
        .list(Paging::default(), BlocklistQuery::default())
        .await
        .unwrap();
}

// ----- wanted -----------------------------------------------------------

#[tokio::test]
async fn wanted_missing_sends_every_param_when_set() {
    let mut wire = Wire::default();
    let mock = sends(
        Method::GET,
        "/api/v3/wanted/missing",
        &[
            ("monitored", &["true"]),
            ("includeSeries", &["false"]),
            ("includeImages", &["true"]),
        ],
    );
    wire.mount(mock, empty_page());

    wire.client()
        .wanted()
        .missing(
            Paging::default(),
            WantedMissingQuery {
                monitored: Some(true),
                include_series: Some(false),
                include_images: Some(true),
            },
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn wanted_missing_omits_unset_params() {
    let mut wire = Wire::default();
    let mock = omits(
        Method::GET,
        "/api/v3/wanted/missing",
        &["monitored", "includeSeries", "includeImages"],
    );
    wire.mount(mock, empty_page());

    wire.client()
        .wanted()
        .missing(Paging::default(), WantedMissingQuery::default())
        .await
        .unwrap();
}

#[tokio::test]
async fn wanted_cutoff_sends_every_param_when_set() {
    let mut wire = Wire::default();
    let mock = sends(
        Method::GET,
        "/api/v3/wanted/cutoff",
        &[
            ("monitored", &["false"]),
            ("includeSeries", &["true"]),
            ("includeEpisodeFile", &["true"]),
            ("includeImages", &["false"]),
        ],
    );
    wire.mount(mock, empty_page());

    wire.client()
        .wanted()
        .cutoff_unmet(
            Paging::default(),
            WantedCutoffQuery {
                monitored: Some(false),
                include_series: Some(true),
                include_episode_file: Some(true),
                include_images: Some(false),
            },
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn wanted_cutoff_omits_unset_params() {
    let mut wire = Wire::default();
    let mock = omits(
        Method::GET,
        "/api/v3/wanted/cutoff",
        &[
            "monitored",
            "includeSeries",
            "includeEpisodeFile",
            "includeImages",
        ],
    );
    wire.mount(mock, empty_page());

    wire.client()
        .wanted()
        .cutoff_unmet(Paging::default(), WantedCutoffQuery::default())
        .await
        .unwrap();
}

/// Calendar, queue, history and both wanted lists send no `includeSeries`
/// or `includeEpisode` unless the caller sets them.
#[tokio::test]
async fn include_flags_absent_unless_set() {
    let mut wire = Wire::default();
    let includes = ["includeSeries", "includeEpisode"];
    wire.mount(
        omits(Method::GET, "/api/v3/calendar", &includes),
        serde_json::json!([]),
    );
    for route in [
        "/api/v3/queue",
        "/api/v3/history",
        "/api/v3/wanted/missing",
        "/api/v3/wanted/cutoff",
    ] {
        wire.mount(omits(Method::GET, route, &includes), empty_page());
    }

    let client = wire.client();
    client
        .calendar()
        .list(CalendarQuery::default())
        .await
        .unwrap();
    client
        .queue()
        .list(Paging::default(), QueueQuery::default())
        .await
        .unwrap();
    client
        .history()
        .list(Paging::default(), HistoryQuery::default())
        .await
        .unwrap();
    client
        .wanted()
        .missing(Paging::default(), WantedMissingQuery::default())
        .await
        .unwrap();
    client
        .wanted()
        .cutoff_unmet(Paging::default(), WantedCutoffQuery::default())
        .await
        .unwrap();
}

// ----- queue removal ----------------------------------------------------

#[tokio::test]
async fn queue_remove_sends_change_category_when_set() {
    let mut wire = Wire::default();
    let mock = sends(
        Method::DELETE,
        "/api/v3/queue/5",
        &[
            ("removeFromClient", &["false"]),
            ("changeCategory", &["true"]),
        ],
    );
    wire.mount(mock, serde_json::json!({}));

    wire.client()
        .queue()
        .delete(
            id(5),
            sonarr_core::client::QueueRemoval {
                remove_from_client: Some(models::RemoveFromClient::No),
                blocklist: models::Blocklist::No,
                skip_redownload: models::SkipRedownload::No,
                change_category: Some(true),
            },
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn queue_remove_omits_change_category_when_unset() {
    let mut wire = Wire::default();
    let mock = omits(
        Method::DELETE,
        "/api/v3/queue/5",
        &["removeFromClient", "changeCategory"],
    );
    wire.mount(mock, serde_json::json!({}));

    wire.client()
        .queue()
        .delete(
            id(5),
            sonarr_core::client::QueueRemoval {
                remove_from_client: None,
                blocklist: models::Blocklist::No,
                skip_redownload: models::SkipRedownload::No,
                change_category: None,
            },
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn queue_remove_bulk_sends_change_category_only_when_set() {
    let mut wire = Wire::default();
    wire.answer(
        sends(
            Method::DELETE,
            "/api/v3/queue/bulk",
            &[
                ("removeFromClient", &["false"]),
                ("changeCategory", &["true"]),
            ],
        ),
        Canned::text(200, ""),
    );
    wire.answer(
        omits(
            Method::DELETE,
            "/api/v3/queue/bulk",
            &["removeFromClient", "changeCategory"],
        ),
        Canned::text(200, ""),
    );

    let client = wire.client();
    client
        .queue()
        .bulk_delete(
            ids([11, 22]),
            sonarr_core::client::QueueRemoval {
                remove_from_client: Some(models::RemoveFromClient::No),
                blocklist: models::Blocklist::No,
                skip_redownload: models::SkipRedownload::No,
                change_category: Some(true),
            },
        )
        .await
        .unwrap();
    client
        .queue()
        .bulk_delete(
            ids([11, 22]),
            sonarr_core::client::QueueRemoval {
                remove_from_client: None,
                blocklist: models::Blocklist::No,
                skip_redownload: models::SkipRedownload::No,
                change_category: None,
            },
        )
        .await
        .unwrap();
}

// ----- naming examples --------------------------------------------------

const NAMING_KEYS: [&str; 13] = [
    "renameEpisodes",
    "replaceIllegalCharacters",
    "colonReplacementFormat",
    "customColonReplacementFormat",
    "multiEpisodeStyle",
    "standardEpisodeFormat",
    "dailyEpisodeFormat",
    "animeEpisodeFormat",
    "seriesFolderFormat",
    "seasonFolderFormat",
    "specialsFolderFormat",
    "id",
    "resourceName",
];

#[tokio::test]
async fn naming_config_examples_sends_every_param_when_set() {
    let mut wire = Wire::default();
    let mock = sends(
        Method::GET,
        "/api/v3/config/naming/examples",
        &[
            ("renameEpisodes", &["true"]),
            ("replaceIllegalCharacters", &["false"]),
            ("colonReplacementFormat", &["4"]),
            ("customColonReplacementFormat", &[" -"]),
            ("multiEpisodeStyle", &["5"]),
            (
                "standardEpisodeFormat",
                &["{Series Title} - S{season:00}E{episode:00}"],
            ),
            ("dailyEpisodeFormat", &["{Series Title} - {Air-Date}"]),
            ("animeEpisodeFormat", &["{Series Title} - {absolute:000}"]),
            ("seriesFolderFormat", &["{Series Title}"]),
            ("seasonFolderFormat", &["Season {season:00}"]),
            ("specialsFolderFormat", &["Specials"]),
            ("id", &["1"]),
            ("resourceName", &["naming"]),
        ],
    );
    wire.mount(mock, serde_json::json!({}));

    wire.client()
        .settings::<sonarr_core::client::settings::Naming>()
        .examples(NamingExamplesQuery {
            rename_episodes: Some(true),
            replace_illegal_characters: Some(false),
            colon_replacement_format: Some(4),
            custom_colon_replacement_format: Some(" -".to_string()),
            multi_episode_style: Some(5),
            standard_episode_format: Some("{Series Title} - S{season:00}E{episode:00}".to_string()),
            daily_episode_format: Some("{Series Title} - {Air-Date}".to_string()),
            anime_episode_format: Some("{Series Title} - {absolute:000}".to_string()),
            series_folder_format: Some("{Series Title}".to_string()),
            season_folder_format: Some("Season {season:00}".to_string()),
            specials_folder_format: Some("Specials".to_string()),
            id: Some(1),
            resource_name: Some("naming".to_string()),
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn naming_config_examples_omits_unset_params() {
    let mut wire = Wire::default();
    let mock = omits(Method::GET, "/api/v3/config/naming/examples", &NAMING_KEYS);
    wire.mount(mock, serde_json::json!({}));

    wire.client()
        .settings::<sonarr_core::client::settings::Naming>()
        .examples(NamingExamplesQuery::default())
        .await
        .unwrap();
}

#[tokio::test]
async fn naming_config_examples_never_fills_in_id() {
    let mut wire = Wire::default();
    let mock = omits(Method::GET, "/api/v3/config/naming/examples", &["id"])
        .and_sends("standardEpisodeFormat", &["{Episode Title}"]);
    wire.mount(mock, serde_json::json!({}));

    wire.client()
        .settings::<sonarr_core::client::settings::Naming>()
        .examples(NamingExamplesQuery {
            standard_episode_format: Some("{Episode Title}".to_string()),
            ..NamingExamplesQuery::default()
        })
        .await
        .unwrap();
}
