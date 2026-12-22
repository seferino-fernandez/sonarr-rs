use serde_json::json;
use sonarr_catalog::ops::{calendar, episode_files, episodes, series};
use sonarr_core::Method;

use super::{check, refuses, run, sent, sonarr};

#[tokio::test]
async fn calendar_bounds_take_dates_or_timestamps_and_default_to_a_week() {
    check::<calendar::List>(
        json!({"start": "2026-06-24", "end": "2026-06-25T12:00:00+02:00", "tags": ["anime"]}),
        &[(Method::GET, "/api/v3/calendar", json!([{"id": 1, "title": "Pilot", "overview": "x"}]))],
        &["GET /api/v3/calendar?start=2026-06-24T00:00:00+00:00&end=2026-06-25T10:00:00+00:00&unmonitored=false&includeSeries=true&tags=anime"],
        json!({"items": [{"id": 1, "title": "Pilot"}], "count": 1}),
    )
    .await;
    refuses::<calendar::List>(
        json!({"start": "June"}),
        "start must be YYYY-MM-DD or an RFC 3339 timestamp",
    )
    .await;
    refuses::<calendar::List>(
        json!({"end": "June"}),
        "end must be YYYY-MM-DD or an RFC 3339 timestamp",
    )
    .await;

    let memory = sonarr(&[(Method::GET, "/api/v3/calendar", json!([]))]);
    run::<calendar::List>(&memory, json!({"verbose": true}))
        .await
        .unwrap();
    let request = memory.requests().pop().unwrap();
    let start = &request.query[0];
    let end = &request.query[1];
    let today = jiff::Timestamp::now()
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .date();
    let week = today.checked_add(jiff::Span::new().days(7)).unwrap();
    assert_eq!(
        start,
        &("start".to_owned(), format!("{today}T00:00:00+00:00"))
    );
    assert_eq!(end, &("end".to_owned(), format!("{week}T00:00:00+00:00")));
}

#[tokio::test]
async fn series_list_pages_locally_and_projects_unless_verbose() {
    let library = json!([
        {"id": 1, "title": "A", "overview": "x"},
        {"id": 2, "title": "B", "overview": "y"},
        {"id": 3, "title": "C", "overview": "z"}
    ]);
    check::<series::ListPage>(
        json!({"page": 2, "page_size": 2, "tvdb_id": 81189, "include_season_images": true}),
        &[(Method::GET, "/api/v3/series", library.clone())],
        &["GET /api/v3/series?tvdbId=81189&includeSeasonImages=true"],
        json!({"items": [{"id": 3, "title": "C"}], "count": 1, "page": 2, "page_size": 2, "total_records": 3}),
    )
    .await;
    check::<series::ListPage>(
        json!({"verbose": true}),
        &[(Method::GET, "/api/v3/series", library)],
        &["GET /api/v3/series"],
        json!({"items": [
            {"id": 1, "title": "A", "overview": "x"},
            {"id": 2, "title": "B", "overview": "y"},
            {"id": 3, "title": "C", "overview": "z"}
        ], "count": 3, "page": 1, "page_size": 25, "total_records": 3}),
    )
    .await;
}

#[tokio::test]
async fn series_reads_send_their_options() {
    check::<series::Get>(
        json!({"id": 7, "include_season_images": true}),
        &[(
            Method::GET,
            "/api/v3/series/{id}",
            json!({"id": 7, "overview": "x"}),
        )],
        &["GET /api/v3/series/7?includeSeasonImages=true"],
        json!({"id": 7, "overview": "x"}),
    )
    .await;
    check::<series::Lookup>(
        json!({"term": "wire", "verbose": true}),
        &[(
            Method::GET,
            "/api/v3/series/lookup",
            json!([{"title": "The Wire", "overview": "x"}]),
        )],
        &["GET /api/v3/series/lookup?term=wire"],
        json!({"items": [{"title": "The Wire", "overview": "x"}], "count": 1}),
    )
    .await;
    refuses::<series::Lookup>(json!({"term": " "}), "term must not be empty").await;
    check::<series::RenamePreview>(
        json!({"series_id": 7, "season_number": 0}),
        &[(
            Method::GET,
            "/api/v3/rename",
            json!([{"episodeFileId": 3, "seriesId": 7}]),
        )],
        &["GET /api/v3/rename?seriesId=7&seasonNumber=0"],
        json!({"items": [{"episodeFileId": 3}], "count": 1}),
    )
    .await;
}

#[tokio::test]
async fn series_add_looks_up_the_tvdb_id() {
    check::<series::Add>(
        json!({"tvdb_id": 81189, "quality_profile_id": 4, "root_folder": "/tv", "language_profile_id": 1, "monitored": true}),
        &[
            (Method::GET, "/api/v3/series/lookup", json!([{"title": "Breaking Bad", "tvdbId": 81189}])),
            (Method::POST, "/api/v3/series", json!({"id": 9, "title": "Breaking Bad"})),
        ],
        &[
            "GET /api/v3/series/lookup?term=tvdb:81189",
            r#"POST /api/v3/series {"languageProfileId":1,"monitored":true,"qualityProfileId":4,"rootFolderPath":"/tv","title":"Breaking Bad","tvdbId":81189}"#,
        ],
        json!({"id": 9, "title": "Breaking Bad"}),
    )
    .await;
}

#[tokio::test]
async fn a_series_update_sends_the_whole_series_to_its_id() {
    let series = json!({"id": 7, "title": "Severance", "path": "/tv/Severance"});
    check::<series::Update>(
        json!({"resource": series.clone(), "move_files": true}),
        &[(Method::PUT, "/api/v3/series/{id}", series.clone())],
        &[r#"PUT /api/v3/series/7?moveFiles=true {"id":7,"path":"/tv/Severance","title":"Severance"}"#],
        series.clone(),
    )
    .await;
    check::<series::Update>(
        json!({"resource": series.clone()}),
        &[(Method::PUT, "/api/v3/series/{id}", series.clone())],
        &[r#"PUT /api/v3/series/7 {"id":7,"path":"/tv/Severance","title":"Severance"}"#],
        series,
    )
    .await;
    refuses::<series::Update>(
        json!({"resource": {"title": "Severance"}}),
        "resource: a series update needs the series id",
    )
    .await;
}

#[tokio::test]
async fn series_writes_send_their_edits() {
    check::<series::SetMonitored>(
        json!({"id": 7, "monitored": false}),
        &[
            (
                Method::GET,
                "/api/v3/series/{id}",
                json!({"id": 7, "monitored": true}),
            ),
            (
                Method::PUT,
                "/api/v3/series/{id}",
                json!({"id": 7, "monitored": false}),
            ),
        ],
        &[
            "GET /api/v3/series/7",
            r#"PUT /api/v3/series/7 {"id":7,"monitored":false}"#,
        ],
        json!({"id": 7, "monitored": false}),
    )
    .await;
    check::<series::SeasonPass>(
        json!({"series": [{"id": 7, "monitored": true, "seasons": [{"season_number": 1, "monitored": false}]}], "monitor": "future"}),
        &[(Method::POST, "/api/v3/seasonpass", json!({}))],
        &[r#"POST /api/v3/seasonpass {"monitoringOptions":{"monitor":"future"},"series":[{"id":7,"monitored":true,"seasons":[{"monitored":false,"seasonNumber":1}]}]}"#],
        json!({"ids": [7], "count": 1}),
    )
    .await;
    check::<series::SeasonPass>(
        json!({"series": [{"id": 8}]}),
        &[(Method::POST, "/api/v3/seasonpass", json!({}))],
        &[r#"POST /api/v3/seasonpass {"series":[{"id":8}]}"#],
        json!({"ids": [8], "count": 1}),
    )
    .await;
    // Either refinement alone still builds monitoring options, which core
    // refuses without `monitor`.
    for option in [
        "ignore_episodes_with_files",
        "ignore_episodes_without_files",
    ] {
        let mut args = json!({"series": [{"id": 9}]});
        args[option] = json!(true);
        refuses::<series::SeasonPass>(
            args,
            "ignore_episodes_with_files and ignore_episodes_without_files require monitor",
        )
        .await;
    }
    refuses::<series::SeasonPass>(json!({"series": []}), "series must contain at least one id")
        .await;
    check::<series::Delete>(
        json!({"id": 7, "delete_files": true, "add_import_list_exclusion": true}),
        &[(Method::DELETE, "/api/v3/series/{id}", json!({}))],
        &["DELETE /api/v3/series/7?deleteFiles=true&addImportListExclusion=true"],
        json!({"ids": [7], "count": 1}),
    )
    .await;
}

#[tokio::test]
async fn series_bulk_tools_send_their_ids_and_settings() {
    check::<series::BulkEdit>(
        json!({"ids": [1, 2], "monitored": true, "monitor_new_items": "all", "quality_profile_id": 4,
               "series_type": "anime", "season_folder": true, "root_folder": "/tv", "move_files": true,
               "tags": [3], "apply_tags": "add"}),
        &[(Method::PUT, "/api/v3/series/editor", json!([{"id": 1, "title": "A", "overview": "x"}]))],
        &[r#"PUT /api/v3/series/editor {"applyTags":"add","monitorNewItems":"all","monitored":true,"moveFiles":true,"qualityProfileId":4,"rootFolderPath":"/tv","seasonFolder":true,"seriesIds":[1,2],"seriesType":"anime","tags":[3]}"#],
        json!({"items": [{"id": 1, "title": "A"}], "count": 1}),
    )
    .await;
    check::<series::BulkDelete>(
        json!({"ids": [1, 2], "delete_files": true}),
        &[(Method::DELETE, "/api/v3/series/editor", json!({}))],
        &[r#"DELETE /api/v3/series/editor {"deleteFiles":true,"seriesIds":[1,2]}"#],
        json!({"ids": [1, 2], "count": 2}),
    )
    .await;
    refuses::<series::BulkDelete>(json!({"ids": []}), "ids must contain at least one id").await;
}

#[tokio::test]
async fn episode_tools_send_their_filters_and_ids() {
    check::<episodes::List>(
        json!({"series_id": 7, "season_number": 1, "episode_ids": [4], "episode_file_id": 5,
               "include_series": true, "include_episode_file": false, "include_images": true}),
        &[(Method::GET, "/api/v3/episode", json!([{"id": 4, "overview": "x"}]))],
        &["GET /api/v3/episode?seriesId=7&seasonNumber=1&episodeIds=4&episodeFileId=5&includeSeries=true&includeEpisodeFile=false&includeImages=true"],
        json!({"items": [{"id": 4}], "count": 1}),
    )
    .await;
    check::<episodes::SetMonitored>(
        json!({"episode_ids": [4, 5], "monitored": true}),
        &[(
            Method::PUT,
            "/api/v3/episode/monitor",
            json!([{"id": 4, "overview": "x"}]),
        )],
        &[r#"PUT /api/v3/episode/monitor {"episodeIds":[4,5],"monitored":true}"#],
        json!({"items": [{"id": 4}], "count": 1}),
    )
    .await;
    refuses::<episodes::SetMonitored>(
        json!({"episode_ids": [], "monitored": true}),
        "episode_ids must contain at least one id",
    )
    .await;
    check::<episode_files::List>(
        json!({"series_id": 7, "episode_file_ids": [3], "verbose": true}),
        &[(
            Method::GET,
            "/api/v3/episodefile",
            json!([{"id": 3, "path": "/a"}]),
        )],
        &["GET /api/v3/episodefile?seriesId=7&episodeFileIds=3"],
        json!({"items": [{"id": 3, "path": "/a"}], "count": 1}),
    )
    .await;
    check::<episode_files::BulkUpdate>(
        json!({"resource": [{"id": 3, "releaseGroup": "NTb"}]}),
        &[(
            Method::PUT,
            "/api/v3/episodefile/bulk",
            json!([{"id": 3, "path": "/a"}]),
        )],
        &[r#"PUT /api/v3/episodefile/bulk [{"id":3,"releaseGroup":"NTb"}]"#],
        json!({"items": [{"id": 3}], "count": 1}),
    )
    .await;
    let memory = sonarr(&[
        (
            Method::GET,
            "/api/v3/episodefile",
            json!([{"id": 3, "seriesId": 7}]),
        ),
        (Method::DELETE, "/api/v3/episodefile/bulk", json!({})),
    ]);
    let result = run::<episode_files::BulkDelete>(&memory, json!({"ids": [3]})).await;
    assert_eq!(result, Ok(json!({"ids": [3], "count": 1})));
    assert_eq!(sent(&memory).len(), 2);
    refuses::<episode_files::BulkDelete>(json!({"ids": []}), "ids must contain at least one id")
        .await;
}

#[cfg(feature = "v5")]
#[tokio::test]
async fn a_season_update_sends_the_season() {
    check::<series::UpdateSeason>(
        json!({"series_id": 7, "season": {"seasonNumber": 1, "monitored": true}}),
        &[
            (
                Method::GET,
                "/api",
                crate::common::fixture("v3", "api_info_v5_current"),
            ),
            (
                Method::PUT,
                "/api/v5/series/{id}/season",
                json!({"seasonNumber": 1, "monitored": true}),
            ),
        ],
        &[
            "GET /api",
            r#"PUT /api/v5/series/7/season {"monitored":true,"seasonNumber":1}"#,
        ],
        json!({"seasonNumber": 1, "monitored": true}),
    )
    .await;
    refuses::<series::UpdateSeason>(
        json!({"series_id": 7, "season": [1]}),
        "season must be a JSON object (season)",
    )
    .await;
}
