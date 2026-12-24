//! Output carries every value as Sonarr sent it, and the `metadata` commands.

use predicates::str::{contains, diff};
use serde_json::json;
use sonarr_core::Method;
use sonarr_core::testing::Canned;

use crate::common::memory;
use crate::common::{
    fixture, import_list_with_secret, indexer_with_secret, json_body, notification_with_secret,
    run_against, sent, sonarr,
};

/// The metadata resource the metadata commands render, as id `1` named
/// `Kodi (XBMC) / Emby`.
fn metadata_fixture() -> serde_json::Value {
    let mut metadata = fixture("v3", "metadata");
    if let Some(object) = metadata.as_object_mut() {
        object.insert("id".to_owned(), json!(1));
        object.insert("name".to_owned(), json!("Kodi (XBMC) / Emby"));
    }
    metadata
}

/// What `metadata get 1` prints in `format` for `resource`.
fn metadata_get(resource: &serde_json::Value, format: &str) -> String {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/{kind}/{id}", 200, resource);
    run_against(&memory, &["--output", format, "metadata", "get", "1"])
}

/// Values that look like credentials in every place a provider can hold one.
fn credential_fields() -> serde_json::Value {
    json!([
        {"order": 100, "name": "password", "label": "Password", "privacy": "password",
         "value": "value-password"},
        {"order": 101, "name": "apiKey", "label": "API Key", "privacy": "apiKey",
         "value": "value-api-key"},
        {"order": 102, "name": "username", "label": "Username", "privacy": "userName",
         "value": "value-user"},
        {"order": 103, "name": "accessToken", "label": "Token", "privacy": "normal",
         "value": "value-token"},
        {"order": 104, "name": "feedUrl", "label": "Feed", "privacy": "normal",
         "value": "https://user:pw@t.example/rss?passkey=value-passkey"},
        {"order": 105, "name": "headers", "label": "Headers", "privacy": "normal",
         "value": [{"key": "Authorization", "value": "Bearer value-header"}]}
    ])
}

/// Every provider command prints `get`, `list` and `schema` values exactly as
/// Sonarr sent them.
#[test]
fn provider_reads_print_every_value_as_sonarr_sent_it() {
    for (command, mut resource) in [
        ("indexers", indexer_with_secret()),
        ("download-clients", indexer_with_secret()),
        ("notifications", notification_with_secret()),
        ("import-lists", import_list_with_secret()),
        ("metadata", metadata_fixture()),
    ] {
        resource["fields"] = credential_fields();
        resource["password"] = json!("value-extra");
        let memory = memory();
        memory.respond(Method::GET, "/api/v3/{kind}/{id}", 200, resource.clone());
        memory.respond(Method::GET, "/api/v3/{kind}", 200, json!([resource]));
        memory.respond(Method::GET, "/api/v3/{kind}/schema", 200, json!([resource]));
        let run = |format: &str, args: &[&str]| {
            run_against(&memory, &[&["--output", format, command], args].concat())
        };

        let get: serde_json::Value = serde_json::from_str(&run("json", &["get", "1"])).unwrap();
        for key in ["fields", "password"] {
            assert_eq!(get[key], resource[key], "{command} get");
        }
        for operation in ["list", "schema"] {
            let items: serde_json::Value =
                serde_json::from_str(&run("json", &[operation])).unwrap();
            assert_eq!(
                items[0]["fields"], resource["fields"],
                "{command} {operation}"
            );
        }
        for format in ["csv", "table"] {
            let stdout = run(format, &["get", "1"]);
            assert!(!stdout.contains("********"), "{command} {format}: {stdout}");
            for value in [
                "value-password",
                "value-user",
                "value-token",
                "value-passkey",
            ] {
                assert!(
                    stdout.contains(value),
                    "{command} {format} {value}: {stdout}"
                );
            }
        }
    }
}

/// Release URLs and guids, which can hold an indexer key, are printed as sent,
/// so a guid copied from the output can be grabbed.
#[test]
fn releases_print_urls_and_guids_as_sonarr_sent_them() {
    let url = "https://indexer.example/api?t=get&id=1&apikey=value-api-key";
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/release",
        200,
        json!([{"guid": url, "downloadUrl": url, "indexerId": 1, "title": "Show S01E01"}]),
    );
    let stdout = run_against(
        &memory,
        &[
            "--output",
            "json",
            "releases",
            "search",
            "--episode-id",
            "1",
        ],
    );
    let releases: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(releases[0]["guid"], url);
    assert_eq!(releases[0]["downloadUrl"], url);
}

#[test]
fn metadata_reads_render_all_formats() {
    let resource = metadata_fixture();
    for (args, route, path, body, golden) in [
        (
            vec!["list"],
            "/api/v3/{kind}",
            "/api/v3/metadata",
            json!([resource]),
            "summary",
        ),
        (
            vec!["get", "1"],
            "/api/v3/{kind}/{id}",
            "/api/v3/metadata/1",
            resource.clone(),
            "get",
        ),
        (
            vec!["schema"],
            "/api/v3/{kind}/schema",
            "/api/v3/metadata/schema",
            json!([resource]),
            "schema",
        ),
        (
            vec!["schema", "--implementation", "xbmcmetadata"],
            "/api/v3/{kind}/schema",
            "/api/v3/metadata/schema",
            json!([resource]),
            "schema_detail",
        ),
    ] {
        let memory = memory();
        memory.respond(Method::GET, route, 200, body);
        for format in ["json", "csv", "table"] {
            let mut command = vec!["--output", format, "metadata"];
            command.extend(args.iter().copied());
            insta::assert_snapshot!(
                format!("metadata_{golden}_{format}"),
                format!("{}␄", run_against(&memory, &command))
            );
        }
        assert_eq!(sent(&memory), vec![format!("GET {path}"); 3]);
        assert!(
            memory
                .requests()
                .iter()
                .all(|request| request.query.is_empty())
        );
    }
}

#[test]
fn metadata_create_and_update_send_resources_and_render_all_formats() {
    for (operation, verb, route, path) in [
        ("create", Method::POST, "/api/v3/{kind}", "/api/v3/metadata"),
        (
            "update",
            Method::PUT,
            "/api/v3/{kind}/{id}",
            "/api/v3/metadata/1",
        ),
    ] {
        for force_save in [false, true] {
            let memory = memory();
            let resource = metadata_fixture();
            let mut expected = resource.clone();
            if operation == "create" {
                expected.as_object_mut().unwrap().remove("id");
            }
            memory.respond(verb.clone(), route, 200, resource.clone());
            let force_flag: &[&str] = if force_save { &["--force-save"] } else { &[] };
            for format in ["json", "csv", "table"] {
                let args = [
                    &["--output", format, "metadata", operation, "-"],
                    force_flag,
                ]
                .concat();
                sonarr()
                    .against(&memory)
                    .args(args)
                    .write_stdin(resource.to_string())
                    .assert()
                    .success()
                    .stdout(diff(metadata_get(&resource, format)));
            }
            assert_eq!(sent(&memory), vec![format!("{verb} {path}"); 3]);
            let query: &[(String, String)] = if force_save {
                &[("forceSave".to_owned(), "true".to_owned())]
            } else {
                &[]
            };
            for request in memory.requests() {
                assert_eq!(json_body(&request), &expected);
                assert_eq!(request.query, query);
            }
        }
    }
}

#[test]
fn metadata_delete_prints_receipt() {
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/{kind}/{id}", Canned::text(200, ""));
    let stdout = run_against(&memory, &["--output", "json", "metadata", "delete", "1"]);
    assert_eq!(
        stdout,
        "{\n  \"operation\": \"delete\",\n  \"metadataIds\": [\n    1\n  ],\n  \"count\": 1,\n  \"queued\": false\n}\n"
    );
    assert_eq!(sent(&memory), ["DELETE /api/v3/metadata/1"]);
}

#[test]
fn metadata_test_posts_the_fetched_resource() {
    let memory = memory();
    let resource = metadata_fixture();
    memory.respond(Method::GET, "/api/v3/{kind}/{id}", 200, resource.clone());
    memory.respond_with(Method::POST, "/api/v3/{kind}/test", Canned::text(200, ""));
    let stdout = run_against(&memory, &["--output", "json", "metadata", "test", "1"]);
    assert_eq!(
        stdout,
        "{\n  \"isValid\": true,\n  \"validationFailures\": []\n}\n"
    );
    assert_eq!(
        sent(&memory),
        ["GET /api/v3/metadata/1", "POST /api/v3/metadata/test"]
    );
    let requests = memory.requests();
    assert_eq!(json_body(&requests[1]), &resource);
}

#[test]
fn metadata_test_all_backfills_names_and_renders_results() {
    let memory = memory();
    memory.respond(
        Method::POST,
        "/api/v3/{kind}/testall",
        200,
        json!([{"id": 1, "isValid": true, "validationFailures": []}]),
    );
    memory.respond(
        Method::GET,
        "/api/v3/{kind}",
        200,
        json!([metadata_fixture()]),
    );
    let stdout = run_against(&memory, &["--output", "csv", "metadata", "test-all"]);
    assert_eq!(
        stdout,
        "ID,Name,Valid,Failures\n1,Kodi (XBMC) / Emby,true,0\n"
    );
    let mut requests = sent(&memory);
    requests.sort();
    assert_eq!(
        requests,
        ["GET /api/v3/metadata", "POST /api/v3/metadata/testall"]
    );
}

#[test]
fn metadata_has_no_bulk_subcommands() {
    for subcommand in ["bulk-edit", "bulk-delete"] {
        sonarr()
            .args(["metadata", subcommand])
            .assert()
            .code(2)
            .stderr(contains(format!("unrecognized subcommand '{subcommand}'")));
    }
}
