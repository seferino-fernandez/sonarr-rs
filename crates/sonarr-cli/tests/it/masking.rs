//! Provider secret masking in every output format, and the `metadata`
//! commands.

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

/// Asserts `<command> get 1` and `<command> list` mask both a `password` and an
/// `apiKey` privacy field of `resource`, served at `/api/v3/endpoint`, in
/// every output format.
fn provider_get_and_list_mask_in_all_formats(
    command: &str,
    endpoint: &str,
    mut resource: serde_json::Value,
) -> anyhow::Result<()> {
    resource
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("provider fixture must be an object"))?
        .insert("id".into(), json!(1));
    // Exercise both privacy values at the display boundary, including metadata
    // implementations whose fields may evolve independently of the CLI.
    resource
        .get_mut("fields")
        .and_then(serde_json::Value::as_array_mut)
        .ok_or_else(|| anyhow::anyhow!("provider fixture must contain fields"))?
        .extend([
            json!({"order": 100, "name": "password", "label": "Password",
            "privacy": "password", "value": "provider-password-regression-secret"}),
            json!({"order": 101, "name": "apiKey", "label": "API Key",
            "privacy": "apiKey", "value": "provider-apikey-regression-secret"}),
        ]);
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/{kind}/{id}", 200, resource.clone());
    memory.respond(Method::GET, "/api/v3/{kind}", 200, json!([resource]));
    for format in ["json", "csv", "table"] {
        for operation in ["get", "list"] {
            let mut args = vec!["--output", format, command, operation];
            if operation == "get" {
                args.push("1");
            }
            let stdout = run_against(&memory, &args);
            anyhow::ensure!(!stdout.contains("provider-password-regression-secret"));
            anyhow::ensure!(!stdout.contains("provider-apikey-regression-secret"));
            if operation == "get" || format == "json" {
                anyhow::ensure!(
                    stdout.contains("********"),
                    "{command} {operation} {format}: {stdout}"
                );
            }
        }
    }
    let get = format!("GET /api/v3/{endpoint}/1");
    let list = format!("GET /api/v3/{endpoint}");
    let expected = [
        get.clone(),
        list.clone(),
        get.clone(),
        list.clone(),
        get,
        list,
    ];
    anyhow::ensure!(sent(&memory) == expected, "sent {:?}", sent(&memory));
    Ok(())
}

#[test]
fn indexer_get_and_list_mask_all_formats() {
    provider_get_and_list_mask_in_all_formats("indexers", "indexer", indexer_with_secret())
        .unwrap();
}

#[test]
fn download_client_get_and_list_mask_all_formats() {
    provider_get_and_list_mask_in_all_formats(
        "download-clients",
        "downloadclient",
        json!({
            "id": 1, "name": "SABnzbd", "implementation": "Sabnzbd",
            "configContract": "SabnzbdSettings", "enable": true,
            "protocol": "usenet", "priority": 1, "tags": [], "fields": []
        }),
    )
    .unwrap();
}

#[test]
fn notification_get_and_list_mask_all_formats() {
    provider_get_and_list_mask_in_all_formats(
        "notifications",
        "notification",
        notification_with_secret(),
    )
    .unwrap();
}

#[test]
fn import_list_get_and_list_mask_all_formats() {
    provider_get_and_list_mask_in_all_formats(
        "import-lists",
        "importlist",
        import_list_with_secret(),
    )
    .unwrap();
}

#[test]
fn metadata_get_and_list_mask_all_formats() {
    provider_get_and_list_mask_in_all_formats("metadata", "metadata", metadata_fixture()).unwrap();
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
