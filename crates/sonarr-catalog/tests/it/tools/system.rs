use serde_json::json;
use sonarr_catalog::ops::{backups, commands, logs, settings};
use sonarr_core::Method;

use super::{check, page, refuses, run, sent, text};

#[tokio::test]
async fn backup_restore_names_the_held_backup() {
    check::<backups::Restore>(
        json!({"id": 5}),
        &[(
            Method::POST,
            "/api/v3/system/backup/restore/{id}",
            json!({"restartRequired": true}),
        )],
        &["POST /api/v3/system/backup/restore/5"],
        json!({"restartRequired": true}),
    )
    .await;
}

#[tokio::test]
async fn log_tools_send_their_level_and_source() {
    check::<logs::List>(
        json!({"page": 2, "page_size": 10, "level": "warn"}),
        &[(Method::GET, "/api/v3/log", page(&json!([{"time": "2026-01-01T00:00:00Z", "level": "warn", "exception": "x"}])))],
        &["GET /api/v3/log?page=2&pageSize=10&level=warn"],
        json!({"items": [{"time": "2026-01-01T00:00:00Z", "level": "warn"}], "count": 1, "page": 2, "page_size": 10, "total_records": 11}),
    )
    .await;
    for (source, path) in [
        ("app", "/api/v3/log/file"),
        ("update", "/api/v3/log/file/update"),
    ] {
        check::<logs::SourceFiles>(
            json!({"source": source, "verbose": true}),
            &[(
                Method::GET,
                path,
                json!([{"filename": "a.txt", "contentsUrl": "/x"}]),
            )],
            &[&format!("GET {path}")],
            json!({"items": [{"filename": "a.txt", "contentsUrl": "/x"}], "count": 1}),
        )
        .await;
    }
    let memory = text(
        Method::GET,
        "/api/v3/log/file/update/{filename}",
        "one\ntwo\n",
    );
    let result = run::<logs::SourceFile>(
        &memory,
        json!({"source": "update", "filename": "u.txt", "tail": 1}),
    )
    .await;
    assert_eq!(
        result,
        Ok(
            json!({"filename": "u.txt", "totalLines": 2, "returnedLines": 1, "truncated": true, "content": "two\n"})
        )
    );
    assert_eq!(sent(&memory), ["GET /api/v3/log/file/update/u.txt"]);
}

#[tokio::test]
async fn command_tools_send_their_targets() {
    let queued = || {
        (
            Method::POST,
            "/api/v3/command",
            json!({"id": 30, "name": "x", "body": {}}),
        )
    };
    let result = json!({"id": 30, "name": "x", "body": {}});
    check::<commands::EpisodeSearch>(
        json!({"episode_ids": [4, 5]}),
        &[queued()],
        &[r#"POST /api/v3/command {"episodeIds":[4,5],"name":"EpisodeSearch"}"#],
        result.clone(),
    )
    .await;
    refuses::<commands::EpisodeSearch>(
        json!({"episode_ids": []}),
        "episode_ids must contain at least one id",
    )
    .await;
    check::<commands::SeasonSearch>(
        json!({"series_id": 7, "season_number": 1}),
        &[queued()],
        &[r#"POST /api/v3/command {"name":"SeasonSearch","seasonNumber":1,"seriesId":7}"#],
        result.clone(),
    )
    .await;
    check::<commands::Run>(
        json!({"name": "DownloadedEpisodesScan", "body": {"path": "/dl"}}),
        &[queued()],
        &[r#"POST /api/v3/command {"name":"DownloadedEpisodesScan","path":"/dl"}"#],
        result.clone(),
    )
    .await;
    check::<commands::Run>(
        json!({"name": "Backup", "body": null}),
        &[queued()],
        &[r#"POST /api/v3/command {"name":"Backup"}"#],
        result,
    )
    .await;
    refuses::<commands::Run>(json!({"name": " "}), "name must not be empty").await;
    refuses::<commands::Run>(
        json!({"name": "Backup", "body": [1]}),
        "body must be a JSON object",
    )
    .await;
}

#[tokio::test]
async fn settings_tools_dispatch_on_their_section() {
    for (section, route) in [
        ("naming", "/api/v3/config/naming"),
        ("media_management", "/api/v3/config/mediamanagement"),
        ("indexer", "/api/v3/config/indexer"),
        ("download_client", "/api/v3/config/downloadclient"),
        ("import_list", "/api/v3/config/importlist"),
    ] {
        check::<settings::AnySection<settings::any::Get>>(
            json!({"section": section}),
            &[(Method::GET, route, json!({"id": 1}))],
            &[&format!("GET {route}")],
            json!({"id": 1}),
        )
        .await;
        let update = format!("{route}/{{id}}");
        check::<settings::AnySection<settings::any::Update>>(
            json!({"section": section, "settings": {"id": 1}}),
            &[(Method::PUT, &update, json!({"id": 1}))],
            &[&format!(r#"PUT {route}/1 {{"id":1}}"#)],
            json!({"id": 1}),
        )
        .await;
    }
    refuses::<settings::AnySection<settings::any::Update>>(
        json!({"section": "naming", "settings": "x"}),
        "settings must be a JSON object (settings section)",
    )
    .await;
    check::<settings::NamingExamples>(
        json!({"id": 1, "rename_episodes": true, "replace_illegal_characters": false,
               "colon_replacement_format": 4, "custom_colon_replacement_format": " -",
               "multi_episode_style": 5, "standard_episode_format": "s", "daily_episode_format": "d",
               "anime_episode_format": "a", "series_folder_format": "f", "season_folder_format": "g",
               "specials_folder_format": "h", "resource_name": "r"}),
        &[(Method::GET, "/api/v3/config/naming/examples", json!({"singleEpisodeExample": "x"}))],
        &["GET /api/v3/config/naming/examples?renameEpisodes=true&replaceIllegalCharacters=false&colonReplacementFormat=4&customColonReplacementFormat= -&multiEpisodeStyle=5&standardEpisodeFormat=s&dailyEpisodeFormat=d&animeEpisodeFormat=a&seriesFolderFormat=f&seasonFolderFormat=g&specialsFolderFormat=h&id=1&resourceName=r"],
        json!({"singleEpisodeExample": "x"}),
    )
    .await;
}
