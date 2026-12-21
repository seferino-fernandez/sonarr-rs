use serde_json::json;
use sonarr_catalog::ops::providers::{AnyBulkKind, AnyKind, any};
use sonarr_core::Method;

use super::{check, refuses};

const KINDS: [(&str, &str); 5] = [
    ("indexer", "indexer"),
    ("download_client", "downloadclient"),
    ("import_list", "importlist"),
    ("notification", "notification"),
    ("metadata", "metadata"),
];

#[tokio::test]
async fn every_kind_reads_and_deletes_through_its_own_endpoints() {
    let stored =
        json!({"id": 21, "name": "Primary", "implementation": "Plex", "tags": [3], "fields": []});
    let summary = json!({"id": 21, "name": "Primary", "implementation": "Plex", "tags": [3]});
    for (kind, path) in KINDS {
        let base = format!("/api/v3/{path}");
        check::<AnyKind<any::List>>(
            json!({"kind": kind}),
            &[(Method::GET, "/api/v3/{kind}", json!([stored.clone()]))],
            &[&format!("GET {base}")],
            json!({"items": [summary.clone()], "count": 1}),
        )
        .await;
        check::<AnyKind<any::List>>(
            json!({"kind": kind, "verbose": true}),
            &[(Method::GET, "/api/v3/{kind}", json!([stored.clone()]))],
            &[&format!("GET {base}")],
            json!({"items": [stored.clone()], "count": 1}),
        )
        .await;
        check::<AnyKind<any::Get>>(
            json!({"kind": kind, "id": 21}),
            &[(Method::GET, "/api/v3/{kind}/{id}", stored.clone())],
            &[&format!("GET {base}/21")],
            stored.clone(),
        )
        .await;
        check::<AnyKind<any::Delete>>(
            json!({"kind": kind, "id": 21}),
            &[(Method::DELETE, "/api/v3/{kind}/{id}", json!({}))],
            &[&format!("DELETE {base}/21")],
            json!({"ids": [21], "count": 1}),
        )
        .await;
    }
}

#[tokio::test]
async fn every_kind_tests_and_writes_through_its_own_endpoints() {
    let stored =
        json!({"id": 21, "name": "Primary", "implementation": "Plex", "tags": [3], "fields": []});
    for (kind, path) in KINDS {
        let base = format!("/api/v3/{path}");
        check::<AnyKind<any::Test>>(
            json!({"kind": kind, "id": 21}),
            &[
                (Method::GET, "/api/v3/{kind}/{id}", stored.clone()),
                (Method::POST, "/api/v3/{kind}/test", json!({})),
            ],
            &[
                &format!("GET {base}/21"),
                &format!("POST {base}/test {stored}"),
            ],
            json!({"isValid": true, "validationFailures": []}),
        )
        .await;
        check::<AnyKind<any::TestAll>>(
            json!({"kind": kind}),
            &[
                (Method::POST, "/api/v3/{kind}/testall", json!([{"id": 21, "isValid": true}])),
                (Method::GET, "/api/v3/{kind}", json!([{"id": 21, "name": "Primary"}])),
            ],
            &[&format!("POST {base}/testall"), &format!("GET {base}")],
            json!({"items": [{"id": 21, "isValid": true, "name": "Primary", "validationFailures": []}], "count": 1}),
        )
        .await;
        check::<AnyKind<any::Update>>(
            json!({"kind": kind, "resource": stored.clone(), "force_save": true}),
            &[(Method::PUT, "/api/v3/{kind}/{id}", stored.clone())],
            &[&format!("PUT {base}/21?forceSave=true {stored}")],
            stored.clone(),
        )
        .await;
        check::<AnyKind<any::Create>>(
            json!({"kind": kind, "resource": {"name": "Primary", "implementation": "Plex"}}),
            &[(Method::POST, "/api/v3/{kind}", stored.clone())],
            &[&format!(
                r#"POST {base} {{"implementation":"Plex","name":"Primary"}}"#
            )],
            stored.clone(),
        )
        .await;
        refuses::<AnyKind<any::Get>>(json!({"kind": kind, "id": 0}), "must be a positive integer")
            .await;
        refuses::<AnyKind<any::Create>>(
            json!({"kind": kind, "resource": [1]}),
            &format!("resource must be a JSON object ({})", what(kind)),
        )
        .await;
    }
}

fn what(kind: &str) -> &'static str {
    match kind {
        "indexer" => "indexer",
        "download_client" => "download client",
        "import_list" => "import list",
        "notification" => "notification",
        _ => "metadata consumer",
    }
}

#[tokio::test]
async fn a_schema_lists_templates_or_returns_the_one_asked_for() {
    let templates = json!([
        {"implementation": "Plex", "implementationName": "Plex Server", "configContract": "PlexSettings", "fields": []},
        {"implementation": "Emby", "implementationName": "Emby", "configContract": "EmbySettings", "fields": []}
    ]);
    for (kind, path) in KINDS {
        let route = format!("GET /api/v3/{path}/schema");
        check::<AnyKind<any::Schema>>(
            json!({"kind": kind}),
            &[(Method::GET, "/api/v3/{kind}/schema", templates.clone())],
            &[&route],
            json!({"items": [
                {"implementation": "Plex", "implementationName": "Plex Server", "configContract": "PlexSettings"},
                {"implementation": "Emby", "implementationName": "Emby", "configContract": "EmbySettings"}
            ], "count": 2}),
        )
        .await;
        check::<AnyKind<any::Schema>>(
            json!({"kind": kind, "implementation": "emby"}),
            &[(Method::GET, "/api/v3/{kind}/schema", templates.clone())],
            &[&route],
            json!({"items": [templates[1].clone()], "count": 1}),
        )
        .await;
        let memory = super::sonarr(&[(Method::GET, "/api/v3/{kind}/schema", templates.clone())]);
        let unmatched = super::run::<AnyKind<any::Schema>>(
            &memory,
            json!({"kind": kind, "implementation": "Kodi"}),
        )
        .await;
        let noun = if kind == "metadata" {
            "metadata"
        } else {
            what(kind)
        };
        assert_eq!(
            unmatched,
            Err(format!(
                "invalid request: implementation matches no {noun} template; omit it to list them"
            ))
        );
        assert_eq!(super::sent(&memory), [route.as_str()]);
    }
}

#[tokio::test]
async fn bulk_tools_send_each_kinds_settings() {
    let stored = json!([{"id": 4, "name": "A", "implementation": "X", "fields": []}]);
    let edited = json!({"items": [{"id": 4, "name": "A", "implementation": "X"}], "count": 1});
    for (args, path, body) in [
        (
            json!({"kind": "indexer", "ids": [4], "enable_rss": true, "enable_automatic_search": false,
                   "enable_interactive_search": true, "priority": 5, "tags": [3], "apply_tags": "add"}),
            "indexer",
            r#"{"applyTags":"add","enableAutomaticSearch":false,"enableInteractiveSearch":true,"enableRss":true,"ids":[4],"priority":5,"tags":[3]}"#,
        ),
        (
            json!({"kind": "download_client", "ids": [4], "enable": true, "priority": 2,
                   "remove_completed_downloads": true, "remove_failed_downloads": false}),
            "downloadclient",
            r#"{"enable":true,"ids":[4],"priority":2,"removeCompletedDownloads":true,"removeFailedDownloads":false}"#,
        ),
        (
            json!({"kind": "import_list", "ids": [4], "enable_automatic_add": true,
                   "root_folder_path": "/tv", "quality_profile_id": 6}),
            "importlist",
            r#"{"enableAutomaticAdd":true,"ids":[4],"qualityProfileId":6,"rootFolderPath":"/tv"}"#,
        ),
    ] {
        check::<AnyBulkKind<any::BulkEdit>>(
            args,
            &[(Method::PUT, "/api/v3/{kind}/bulk", stored.clone())],
            &[&format!("PUT /api/v3/{path}/bulk {body}")],
            edited.clone(),
        )
        .await;
        let kind = match path {
            "indexer" => "indexer",
            "downloadclient" => "download_client",
            _ => "import_list",
        };
        check::<AnyBulkKind<any::BulkDelete>>(
            json!({"kind": kind, "ids": [4, 5]}),
            &[(Method::DELETE, "/api/v3/{kind}/bulk", json!({}))],
            &[&format!(r#"DELETE /api/v3/{path}/bulk {{"ids":[4,5]}}"#)],
            json!({"ids": [4, 5], "count": 2}),
        )
        .await;
        refuses::<AnyBulkKind<any::BulkDelete>>(
            json!({"kind": kind, "ids": [0]}),
            "must be a positive integer",
        )
        .await;
        refuses::<AnyBulkKind<any::BulkDelete>>(
            json!({"kind": kind, "ids": []}),
            "ids must contain at least one id",
        )
        .await;
    }
}

#[tokio::test]
async fn bulk_edits_refuse_settings_of_other_kinds() {
    for (kind, setting, value, name) in [
        ("indexer", "enable", json!(true), "indexers"),
        ("indexer", "root_folder_path", json!("/tv"), "indexers"),
        (
            "download_client",
            "enable_rss",
            json!(true),
            "download clients",
        ),
        (
            "download_client",
            "quality_profile_id",
            json!(1),
            "download clients",
        ),
        (
            "import_list",
            "enable_interactive_search",
            json!(true),
            "import lists",
        ),
        (
            "import_list",
            "remove_failed_downloads",
            json!(true),
            "import lists",
        ),
        ("import_list", "priority", json!(1), "import lists"),
    ] {
        let mut args = json!({"kind": kind, "ids": [4]});
        args[setting] = value;
        refuses::<AnyBulkKind<any::BulkEdit>>(args, &format!("{setting} does not apply to {name}"))
            .await;
    }
    refuses::<AnyBulkKind<any::BulkEdit>>(
        json!({"kind": "indexer", "ids": [4], "tags": [3]}),
        "tags and apply_tags must be supplied together",
    )
    .await;
}
