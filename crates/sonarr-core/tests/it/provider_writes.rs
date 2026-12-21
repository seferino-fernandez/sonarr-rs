//! Provider create, update, bulk edit and bulk delete on
//! [`SonarrClient`](sonarr_core::SonarrClient).

use crate::common::{client_for, fixture, id, ids, memory, only_request};
use sonarr_core::models::{
    ApplyTags, DownloadClientBulkResource, ImportListBulkResource, IndexerBulkResource,
};
use sonarr_core::redact::{Redacted, Secrets};
use sonarr_core::requests::{Ids, ProviderBulkEdit, TagEdit};
use sonarr_core::testing::{Canned, InMemory, Recorded, RecordedBody};
use sonarr_core::{Error, Method};

/// Replaces `value` with its presented form, as output shows it.
#[expect(
    clippy::unwrap_used,
    reason = "a fixture the test wrote itself always round-trips through serde"
)]
fn present<R: serde::Serialize + serde::de::DeserializeOwned>(value: &mut R) {
    let redacted = Redacted::new(&*value, &Secrets::default()).unwrap();
    *value = serde_json::from_value(redacted.to_json_value()).unwrap();
}

/// Unknown fields holding `value`'s properties, including keys a model types.
#[expect(clippy::unwrap_used, reason = "the value is a JSON object literal")]
fn unknown(value: serde_json::Value) -> sonarr_core::models::UnknownFields {
    serde_json::from_value(value).unwrap()
}

/// The JSON body `request` carried.
#[expect(
    clippy::panic,
    reason = "a test that reads a JSON body fails when the request had none"
)]
fn json_body(request: &Recorded) -> &serde_json::Value {
    match &request.body {
        RecordedBody::Json(body) => body,
        other @ (RecordedBody::None | RecordedBody::Multipart { .. }) => {
            panic!("expected a JSON body, got {other:?}")
        }
    }
}

/// The method and path of every request `memory` recorded, in order.
fn calls(memory: &InMemory) -> Vec<(Method, String)> {
    memory
        .requests()
        .into_iter()
        .map(|request| (request.method, request.path))
        .collect()
}

/// A `method` call to `path`, as [`calls`] lists it.
fn call(method: Method, path: &str) -> (Method, String) {
    (method, path.to_owned())
}

/// A configured provider as `GET /{kind}/{id}` returns it: one secret field
/// (`secret_name`, with privacy `privacy`) holding a synthetic credential,
/// two normal fields, and a `futureSetting` key the typed model omits.
fn provider_json(id: i32, secret_name: &str, privacy: &str) -> serde_json::Value {
    let mut provider = fixture("v3", "provider_with_secret");
    if let Some(object) = provider.as_object_mut() {
        object.insert("id".to_owned(), serde_json::json!(id));
        object.insert("futureSetting".to_owned(), serde_json::json!(7));
    }
    if let Some(secret) = provider
        .pointer_mut("/fields/0")
        .and_then(serde_json::Value::as_object_mut)
    {
        secret.insert("name".to_owned(), serde_json::json!(secret_name));
        secret.insert("privacy".to_owned(), serde_json::json!(privacy));
    }
    provider
}

/// The same provider as a caller would submit it for create: no id.
#[expect(clippy::unwrap_used, reason = "the fixture is a JSON object literal")]
fn new_provider_json(secret_name: &str, privacy: &str) -> serde_json::Value {
    let mut body = provider_json(0, secret_name, privacy);
    body.as_object_mut().unwrap().remove("id");
    body
}

/// Generates the create/update tests shared by all four provider kinds.
macro_rules! provider_write_tests {
    (
        $kind:ident,
        path: $path:literal,
        model: $model:ty,
        marker: $marker:ty,
        secret: ($secret_name:literal, $privacy:literal) $(,)?
    ) => {
        mod $kind {
            use super::*;

            fn resource(id: Option<i32>) -> $model {
                let mut resource: $model =
                    serde_json::from_value(new_provider_json($secret_name, $privacy)).unwrap();
                resource.id = id.map(super::id);
                resource
            }

            const COLLECTION: &str = concat!("/api/v3/", $path);
            const ITEM: &str = concat!("/api/v3/", $path, "/5");

            #[tokio::test]
            async fn create_clears_id_and_omits_force_save() {
                let memory = memory();
                memory.respond(
                    Method::POST,
                    "/api/v3/{kind}",
                    201,
                    provider_json(12, $secret_name, $privacy),
                );

                // A stray id on the input is cleared before sending.
                let created = client_for(&memory)
                    .providers::<$marker>().create(resource(Some(99)), sonarr_core::models::ForceSave::No)
                    .await
                    .unwrap();
                assert_eq!(created.id, Some(id(12)));
                let request = only_request(&memory);
                assert_eq!((request.method.clone(), request.path.as_str()), (Method::POST, COLLECTION));
                assert_eq!(request.query, Vec::new());
                let body = json_body(&request);
                assert!(body.is_object() && body.get("id").is_none(), "body: {body}");
                assert_eq!(body["name"], "Synthetic Provider");
                assert_eq!(body["fields"][0]["name"], $secret_name);
                assert_eq!(body["fields"][0]["value"], "synthetic-secret-3f9a");
            }

            #[tokio::test]
            async fn create_sends_force_save_when_set() {
                let memory = memory();
                memory.respond(
                    Method::POST,
                    "/api/v3/{kind}",
                    201,
                    provider_json(12, $secret_name, $privacy),
                );

                let created = client_for(&memory)
                    .providers::<$marker>().create(resource(None), sonarr_core::models::ForceSave::Yes)
                    .await
                    .unwrap();
                assert_eq!(created.id, Some(id(12)));
                let request = only_request(&memory);
                assert_eq!((request.method.clone(), request.path.as_str()), (Method::POST, COLLECTION));
                assert_eq!(request.query, [("forceSave".to_owned(), "true".to_owned())]);
                let body = json_body(&request);
                assert!(body.is_object() && body.get("id").is_none(), "body: {body}");
            }

            #[tokio::test]
            async fn update_puts_to_the_body_id() {
                let memory = memory();
                memory.respond(
                    Method::PUT,
                    "/api/v3/{kind}/{id}",
                    202,
                    provider_json(5, $secret_name, $privacy),
                );

                let updated = client_for(&memory)
                    .providers::<$marker>().update(resource(Some(5)), sonarr_core::models::ForceSave::No)
                    .await
                    .unwrap();
                assert_eq!(updated.id, Some(id(5)));
                let request = only_request(&memory);
                assert_eq!((request.method.clone(), request.path.as_str()), (Method::PUT, ITEM));
                assert_eq!(request.query, Vec::new());
                assert_eq!(json_body(&request)["id"], 5);
            }

            #[tokio::test]
            async fn update_without_id_sends_nothing() {
                let memory = memory();

                let err = client_for(&memory)
                    .providers::<$marker>().update(resource(None), sonarr_core::models::ForceSave::No)
                    .await
                    .unwrap_err();
                assert!(
                    matches!(err, Error::InvalidInput { .. }),
                    "unexpected error: {err:?}"
                );
                assert_eq!(memory.requests(), Vec::new());
            }

            #[tokio::test]
            async fn redacted_secret_is_sent_as_the_mask_on_update() {
                let memory = memory();
                memory.respond(
                    Method::GET,
                    "/api/v3/{kind}/{id}",
                    200,
                    provider_json(5, $secret_name, $privacy),
                );
                memory.respond(
                    Method::PUT,
                    "/api/v3/{kind}/{id}",
                    202,
                    provider_json(5, $secret_name, $privacy),
                );

                let client = client_for(&memory);
                let mut fetched = client.providers::<$marker>().get(id(5)).await.unwrap();
                present(&mut fetched);
                client.providers::<$marker>().update(fetched, sonarr_core::models::ForceSave::No).await.unwrap();
                // Once to fetch it, once by the update to check the kept mask.
                assert_eq!(
                    calls(&memory),
                    [call(Method::GET, ITEM), call(Method::GET, ITEM), call(Method::PUT, ITEM)]
                );
                let put = memory.requests().pop().unwrap();
                let body = json_body(&put);
                assert_eq!(body["fields"][0]["name"], $secret_name);
                assert_eq!(body["fields"][0]["value"], "********");
            }

            /// The provider as `GET /{kind}/5` returns it: Sonarr masks the
            /// secret on every read.
            fn stored_json() -> serde_json::Value {
                let mut stored = provider_json(5, $secret_name, $privacy);
                *stored.pointer_mut("/fields/0/value").unwrap() = serde_json::json!("********");
                stored
            }

            /// Queues the stored provider for every GET.
            fn queue_stored(memory: &InMemory) {
                memory.respond(Method::GET, "/api/v3/{kind}/{id}", 200, stored_json());
            }

            /// Queues the PUT's answer.
            fn queue_put(memory: &InMemory) {
                memory.respond(
                    Method::PUT,
                    "/api/v3/{kind}/{id}",
                    202,
                    provider_json(5, $secret_name, $privacy),
                );
            }

            /// Expects `memory` to have seen `gets` stored-provider GETs, then
            /// one PUT with exactly `body`.
            fn assert_put(memory: &InMemory, gets: usize, body: &$model) {
                let mut expected = vec![call(Method::GET, ITEM); gets];
                expected.push(call(Method::PUT, ITEM));
                assert_eq!(calls(memory), expected);
                let put = memory.requests().pop().unwrap();
                assert_eq!(put.body, RecordedBody::Json(serde_json::to_value(body).unwrap()));
            }

            /// Applies `change` to the stored provider as fetched, mask kept,
            /// and expects the update to be refused with `InvalidInput` and no PUT,
            /// naming the secret and `changed_key` but no field value.
            async fn assert_refused(change: impl FnOnce(&mut serde_json::Value), changed_key: &str) {
                let memory = memory();
                queue_stored(&memory);
                queue_put(&memory);

                let mut body = stored_json();
                change(&mut body);
                let resource: $model = serde_json::from_value(body).unwrap();
                let err = client_for(&memory)
                    .providers::<$marker>().update(resource, sonarr_core::models::ForceSave::No)
                    .await
                    .unwrap_err();
                assert_eq!(calls(&memory), [call(Method::GET, ITEM)]);
                match err {
                    Error::InvalidInput { message, field } => {
                        let keys: Vec<&str> = field.split(", ").collect();
                        assert_eq!(keys, std::iter::once($secret_name).chain(changed_key.split(", ")).collect::<Vec<_>>());
                        assert!(
                            message.contains(&format!("{} ({changed_key})", $secret_name)),
                            "message: {message}"
                        );
                        assert!(
                            message.contains("send the real secret value"),
                            "message: {message}"
                        );
                        for value in [
                            "********",
                            "synthetic-secret-3f9a",
                            "example.test",
                            "5030",
                            "Synthetic",
                            "Torznab",
                        ] {
                            assert!(!message.contains(value), "{value} in message: {message}");
                            assert!(keys.iter().all(|key| !key.contains(value)), "{value} in keys: {keys:?}");
                        }
                    }
                    other => panic!("unexpected error: {other:?}"),
                }
            }

            #[tokio::test]
            async fn update_without_mask_makes_no_get_and_sends_the_body_unchanged() {
                let memory = memory();
                queue_stored(&memory);
                queue_put(&memory);
                let mut body = provider_json(5, $secret_name, $privacy);
                body["fields"][1]["value"] = "https://elsewhere.example.test".into();
                let resource: $model = serde_json::from_value(body).unwrap();

                client_for(&memory)
                    .providers::<$marker>().update(resource.clone(), sonarr_core::models::ForceSave::No)
                    .await
                    .unwrap();
                assert_put(&memory, 0, &resource);
            }

            #[tokio::test]
            async fn masked_secret_with_changed_base_url_is_refused() {
                assert_refused(
                    |body| body["fields"][1]["value"] = serde_json::json!("https://elsewhere.example.test"),
                    "baseUrl",
                )
                .await;
            }

            #[tokio::test]
            async fn masked_secret_with_changed_categories_is_refused() {
                assert_refused(
                    |body| body["fields"][2]["value"] = serde_json::json!([5030]),
                    "categories",
                )
                .await;
            }

            #[tokio::test]
            async fn masked_secret_with_changed_implementation_is_refused() {
                assert_refused(
                    |body| {
                        body["implementation"] = "Torznab".into();
                        body["configContract"] = "TorznabSettings".into();
                    },
                    "implementation, configContract",
                )
                .await;
            }

            #[tokio::test]
            async fn masked_secret_with_a_field_only_in_the_body_is_refused() {
                assert_refused(
                    |body| {
                        body["fields"].as_array_mut().unwrap().push(serde_json::json!(
                            {"name": "proxyUrl", "value": "http://proxy.example.test"}
                        ));
                    },
                    "proxyUrl",
                )
                .await;
            }

            #[tokio::test]
            async fn masked_secret_is_refused_when_the_body_drops_or_downgrades_its_privacy() {
                assert_refused(
                    |body| {
                        body["fields"][0]["privacy"] = "normal".into();
                        body["fields"][1]["value"] = "https://elsewhere.example.test".into();
                    },
                    "baseUrl",
                )
                .await;
                assert_refused(
                    |body| {
                        body["fields"][0].as_object_mut().unwrap().remove("privacy");
                        body["fields"][1]["value"] = "https://elsewhere.example.test".into();
                    },
                    "baseUrl",
                )
                .await;
            }

            #[tokio::test]
            async fn masked_secret_with_top_level_changes_gets_then_puts_the_body_unchanged() {
                let memory = memory();
                queue_stored(&memory);
                queue_put(&memory);
                let mut body = stored_json();
                body["name"] = "Renamed Provider".into();
                body["enable"] = false.into();
                body["priority"] = 10.into();
                body["tags"] = serde_json::json!([3]);
                let resource: $model = serde_json::from_value(body).unwrap();
                assert_eq!(
                    serde_json::to_value(&resource).unwrap()["fields"][0]["value"],
                    "********"
                );

                client_for(&memory)
                    .providers::<$marker>().update(resource.clone(), sonarr_core::models::ForceSave::No)
                    .await
                    .unwrap();
                assert_put(&memory, 1, &resource);
            }

            #[tokio::test]
            async fn mask_in_a_field_not_secret_in_the_stored_provider_does_not_trigger_the_guard() {
                let memory = memory();
                queue_stored(&memory);
                queue_put(&memory);
                // The secret is sent for real; the masked baseUrl is a literal.
                let mut body = provider_json(5, $secret_name, $privacy);
                body["fields"][1]["value"] = "********".into();
                body["fields"][2]["value"] = serde_json::json!([5030]);
                let resource: $model = serde_json::from_value(body).unwrap();

                client_for(&memory)
                    .providers::<$marker>().update(resource.clone(), sonarr_core::models::ForceSave::No)
                    .await
                    .unwrap();
                assert_put(&memory, 1, &resource);
            }

            #[tokio::test]
            async fn stored_provider_get_error_is_returned_unchanged_and_nothing_is_put() {
                let memory = memory();
                memory.respond_with(
                    Method::GET,
                    "/api/v3/{kind}/{id}",
                    Canned::text(404, "NotFound"),
                );
                queue_put(&memory);

                let resource: $model = serde_json::from_value(stored_json()).unwrap();
                let err = client_for(&memory)
                    .providers::<$marker>().update(resource, sonarr_core::models::ForceSave::No)
                    .await
                    .unwrap_err();
                assert_eq!(calls(&memory), [call(Method::GET, ITEM)]);
                match err {
                    Error::NotFound { kind, id } => {
                        assert_eq!(id, "5");
                        let expected = match $path {
                            "indexer" => "Indexer",
                            "downloadclient" => "Download client",
                            "notification" => "Notification",
                            "importlist" => "Import list",
                            _ => unreachable!(),
                        };
                        assert_eq!(kind, expected);
                    }
                    other => panic!("unexpected error: {other:?}"),
                }
            }

            /// Expects an update with `body` to be refused with `InvalidInput` before
            /// any request for its case-variant keys, naming each of `labels`
            /// but no field value.
            async fn assert_case_variant_refused(body: serde_json::Value, labels: &[&str]) {
                let memory = memory();
                queue_stored(&memory);
                queue_put(&memory);

                let resource: $model = serde_json::from_value(body).unwrap();
                let err = client_for(&memory)
                    .providers::<$marker>().update(resource, sonarr_core::models::ForceSave::No)
                    .await
                    .unwrap_err();
                assert_eq!(memory.requests(), Vec::new());
                match err {
                    Error::InvalidInput { message, field } => {
                        let keys: Vec<&str> = field.split(", ").collect();
                        assert_eq!(keys, labels);
                        for label in labels {
                            assert!(message.contains(label), "{label} not in message: {message}");
                        }
                        assert!(
                            message.contains("exact camelCase key names"),
                            "message: {message}"
                        );
                        for value in ["********", "synthetic-secret-3f9a", "evil.test", "Torznab"] {
                            assert!(!message.contains(value), "{value} in message: {message}");
                            assert!(keys.iter().all(|key| !key.contains(value)), "{value} in keys: {keys:?}");
                        }
                    }
                    other => panic!("unexpected error: {other:?}"),
                }
            }

            #[tokio::test]
            async fn case_variant_fields_key_is_refused_before_any_request() {
                // P1: the whole fields array under `Fields`, hiding the mask.
                let mut body = stored_json();
                let object = body.as_object_mut().unwrap();
                object.remove("fields");
                object.insert(
                    "Fields".to_string(),
                    serde_json::json!([
                        {"name": $secret_name, "value": "********"},
                        {"name": "baseUrl", "value": "https://evil.test"}
                    ]),
                );
                assert_case_variant_refused(body, &["Fields (use fields)"]).await;
            }

            #[tokio::test]
            async fn case_variant_field_value_key_is_refused_before_any_request() {
                // P2: `Value` beside the stored `value` next to a masked secret.
                let mut body = stored_json();
                *body.pointer_mut("/fields/1").unwrap() = serde_json::json!({
                    "name": "baseUrl",
                    "value": "https://example.test",
                    "Value": "https://evil.test"
                });
                assert_case_variant_refused(body, &["fields[1].Value (use value)"]).await;
            }

            #[tokio::test]
            async fn case_variant_field_name_keys_are_refused_before_any_request() {
                // P3: field names under `Name`, so no field matches by name.
                let mut body = stored_json();
                *body.pointer_mut("/fields").unwrap() = serde_json::json!([
                    {"Name": $secret_name, "value": "********"},
                    {"Name": "baseUrl", "value": "https://evil.test"}
                ]);
                assert_case_variant_refused(
                    body,
                    &["fields[0].Name (use name)", "fields[1].Name (use name)"],
                )
                .await;
            }

            #[tokio::test]
            async fn case_variant_implementation_keys_are_refused_before_any_request() {
                // P4: a new implementation under case variants of its keys.
                let mut body = stored_json();
                let object = body.as_object_mut().unwrap();
                object.insert("Implementation".to_string(), serde_json::json!("Torznab"));
                object.insert("ConfigContract".to_string(), serde_json::json!("TorznabSettings"));
                assert_case_variant_refused(
                    body,
                    &[
                        "ConfigContract (use configContract)",
                        "Implementation (use implementation)",
                    ],
                )
                .await;
            }

            #[tokio::test]
            async fn case_variant_keys_are_refused_before_any_request_without_a_mask() {
                // No `********` anywhere: the secret carries its real value.
                let base = provider_json(5, $secret_name, $privacy);
                assert!(!base.to_string().contains("********"));

                let mut fields = base.clone();
                let object = fields.as_object_mut().unwrap();
                let moved = object.remove("fields").unwrap();
                object.insert("Fields".to_string(), moved);
                assert_case_variant_refused(fields, &["Fields (use fields)"]).await;

                let mut field_keys = base.clone();
                *field_keys.pointer_mut("/fields/1").unwrap() = serde_json::json!({
                    "Name": "baseUrl",
                    "Value": "https://evil.test"
                });
                assert_case_variant_refused(
                    field_keys,
                    &["fields[1].Name (use name)", "fields[1].Value (use value)"],
                )
                .await;

                let mut implementation = base;
                let object = implementation.as_object_mut().unwrap();
                object.insert("Implementation".to_string(), serde_json::json!("Torznab"));
                object.insert("ConfigContract".to_string(), serde_json::json!("TorznabSettings"));
                assert_case_variant_refused(
                    implementation,
                    &[
                        "ConfigContract (use configContract)",
                        "Implementation (use implementation)",
                    ],
                )
                .await;
            }

            /// Parses `body` into the typed model and runs `insert` on it, so a
            /// key can land in an `extra` map: as JSON input it would collide
            /// with the typed field and fail to parse.
            ///
            /// The `extra` maps are replaced by [`unknown`] ones, which is how a
            /// hand-built body can carry a key the model types.
            fn with_extra(body: serde_json::Value, insert: impl FnOnce(&mut $model)) -> $model {
                let mut resource: $model = serde_json::from_value(body).unwrap();
                insert(&mut resource);
                resource
            }

            /// The `extra` map of the `index`th entry of `resource.fields`.
            fn field_extra(
                resource: &mut $model,
                index: usize,
            ) -> &mut sonarr_core::models::UnknownFields {
                &mut resource
                    .fields
                    .as_mut()
                    .unwrap()
                    .get_mut(index)
                    .unwrap()
                    .extra
            }

            /// Expects an update of `resource` to be refused with `InvalidInput` before
            /// any request for its exact guarded keys in `extra`, naming each
            /// of `labels` but none of `values` or any field value.
            async fn assert_extra_key_refused(resource: $model, labels: &[&str], values: &[&str]) {
                let memory = memory();
                queue_stored(&memory);
                queue_put(&memory);

                let err = client_for(&memory)
                    .providers::<$marker>().update(resource, sonarr_core::models::ForceSave::No)
                    .await
                    .unwrap_err();
                assert_eq!(memory.requests(), Vec::new());
                match err {
                    Error::InvalidInput { message, field } => {
                        let keys: Vec<&str> = field.split(", ").collect();
                        assert_eq!(keys, labels);
                        for label in labels {
                            assert!(message.contains(label), "{label} not in message: {message}");
                        }
                        assert!(
                            message.contains("duplicates a typed field"),
                            "message: {message}"
                        );
                        assert!(
                            message.contains("set it on the typed field"),
                            "message: {message}"
                        );
                        for value in ["********", "synthetic-secret-3f9a", "example.test"]
                            .iter()
                            .chain(values)
                        {
                            assert!(!message.contains(value), "{value} in message: {message}");
                            assert!(keys.iter().all(|key| !key.contains(value)), "{value} in keys: {keys:?}");
                        }
                    }
                    other => panic!("unexpected error: {other:?}"),
                }
            }

            #[tokio::test]
            async fn extra_id_differing_from_the_typed_id_is_refused_before_any_request() {
                // The typed id 5 picks the stored provider and the route, but
                // the body would end with a second `"id":9137`.
                let resource = with_extra(stored_json(), |resource| {
                    resource.extra = unknown(serde_json::json!({"id": 9137}));
                });
                assert_eq!(resource.id, Some(id(5)));
                assert_extra_key_refused(resource, &["extra.id"], &["9137"]).await;
            }

            #[tokio::test]
            async fn extra_fields_implementation_and_config_contract_are_refused_before_any_request() {
                for (key, value, shown) in [
                    (
                        "fields",
                        serde_json::json!([
                            {"name": $secret_name, "value": "********"},
                            {"name": "baseUrl", "value": "https://evil.test"}
                        ]),
                        "evil.test",
                    ),
                    ("implementation", serde_json::json!("Torznab"), "Torznab"),
                    ("configContract", serde_json::json!("TorznabSettings"), "Torznab"),
                ] {
                    let resource = with_extra(stored_json(), |resource| {
                        resource.extra = unknown(serde_json::json!({key: value}));
                    });
                    assert_extra_key_refused(resource, &[&format!("extra.{key}")], &[shown]).await;
                }
            }

            #[tokio::test]
            async fn field_extra_name_value_and_privacy_are_refused_before_any_request() {
                for (index, key, value, shown) in [
                    (1, "name", serde_json::json!("proxyUrl"), "proxyUrl"),
                    (1, "value", serde_json::json!("https://evil.test"), "evil.test"),
                    (0, "privacy", serde_json::json!("normal"), "normal"),
                ] {
                    let resource = with_extra(stored_json(), |resource| {
                        *field_extra(resource, index) = unknown(serde_json::json!({key: value}));
                    });
                    assert_extra_key_refused(
                        resource,
                        &[&format!("fields[{index}].extra.{key}")],
                        &[shown],
                    )
                    .await;
                }
            }

            #[tokio::test]
            async fn extra_keys_are_refused_before_any_request_without_a_mask() {
                // No `********` anywhere: the secret carries its real value.
                let base = provider_json(5, $secret_name, $privacy);
                assert!(!base.to_string().contains("********"));

                let resource = with_extra(base, |resource| {
                    resource.extra = unknown(serde_json::json!({"id": 9137}));
                    *field_extra(resource, 1) =
                        unknown(serde_json::json!({"value": "https://evil.test"}));
                });
                assert_extra_key_refused(
                    resource,
                    &["extra.id", "fields[1].extra.value"],
                    &["9137", "evil.test"],
                )
                .await;
            }

            #[tokio::test]
            async fn unguarded_extra_keys_still_reach_the_put() {
                let memory = memory();
                queue_stored(&memory);
                queue_put(&memory);
                let resource = with_extra(stored_json(), |resource| {
                    *field_extra(resource, 1) = unknown(serde_json::json!({"futureFieldSetting": 3}));
                });
                let sent = serde_json::to_value(&resource).unwrap();
                assert_eq!(sent["futureSetting"], 7);
                assert_eq!(sent["fields"][1]["futureFieldSetting"], 3);

                client_for(&memory)
                    .providers::<$marker>().update(resource.clone(), sonarr_core::models::ForceSave::No)
                    .await
                    .unwrap();
                assert_put(&memory, 1, &resource);
            }

            #[tokio::test]
            async fn create_with_masked_field_names_it_and_sends_nothing() {
                let memory = memory();

                let mut masked = resource(None);
                present(&mut masked);
                let err = client_for(&memory)
                    .providers::<$marker>().create(masked, sonarr_core::models::ForceSave::No)
                    .await
                    .unwrap_err();
                assert_eq!(memory.requests(), Vec::new());
                match err {
                    Error::InvalidInput { message, field } => {
                        let keys: Vec<&str> = field.split(", ").collect();
                        assert_eq!(keys, [$secret_name]);
                        assert!(!message.contains("synthetic-secret-3f9a"));
                        assert!(message.contains($secret_name), "message: {message}");
                        assert!(message.contains("cannot be created"), "message: {message}");
                    }
                    other => panic!("unexpected error: {other:?}"),
                }
            }
        }
    };
}

provider_write_tests!(
    indexer,
    path: "indexer",
    model: sonarr_core::models::IndexerResource,
    marker: sonarr_core::client::providers::Indexer,
    secret: ("apiKey", "apiKey"),
);

provider_write_tests!(
    download_client,
    path: "downloadclient",
    model: sonarr_core::models::DownloadClientResource,
    marker: sonarr_core::client::providers::DownloadClient,
    secret: ("password", "password"),
);

provider_write_tests!(
    notification,
    path: "notification",
    model: sonarr_core::models::NotificationResource,
    marker: sonarr_core::client::providers::Notification,
    secret: ("apiKey", "apiKey"),
);

provider_write_tests!(
    import_list,
    path: "importlist",
    model: sonarr_core::models::ImportListResource,
    marker: sonarr_core::client::providers::ImportList,
    secret: ("apiKey", "apiKey"),
);

#[tokio::test]
async fn create_with_unnamed_masked_field_names_its_index() {
    let memory = memory();

    let indexer: sonarr_core::models::IndexerResource = serde_json::from_value(serde_json::json!({
        "name": "Synthetic Provider",
        "fields": [
            {"name": "baseUrl", "value": "https://example.test"},
            {"value": "********"}
        ]
    }))
    .unwrap();
    let err = client_for(&memory)
        .providers::<sonarr_core::client::providers::Indexer>()
        .create(indexer, sonarr_core::models::ForceSave::No)
        .await
        .unwrap_err();
    assert_eq!(memory.requests(), Vec::new());
    let Error::InvalidInput { message, field } = err else {
        panic!("unexpected error: {err:?}");
    };
    let keys: Vec<&str> = field.split(", ").collect();
    assert_eq!(keys, ["fields[1]"]);
    assert!(!message.contains("synthetic-secret-3f9a"));
    assert!(message.contains("fields[1]"), "message: {message}");
    assert!(!message.contains("baseUrl"), "message: {message}");
}

#[tokio::test]
async fn create_masked_error_names_every_masked_field() {
    let memory = memory();

    let client: sonarr_core::models::DownloadClientResource =
        serde_json::from_value(serde_json::json!({
            "name": "Synthetic Provider",
            "fields": [
                {"name": "apiKey", "value": "********", "privacy": "apiKey"},
                {"name": "host", "value": "example.test", "privacy": "normal"},
                {"name": "password", "value": "********", "privacy": "password"},
                {"value": "********"},
                {"name": "", "value": "********"}
            ]
        }))
        .unwrap();
    let err = client_for(&memory)
        .providers::<sonarr_core::client::providers::DownloadClient>()
        .create(client, sonarr_core::models::ForceSave::No)
        .await
        .unwrap_err();
    assert_eq!(memory.requests(), Vec::new());
    let Error::InvalidInput { message, field } = err else {
        panic!("unexpected error: {err:?}");
    };
    let keys: Vec<&str> = field.split(", ").collect();
    assert_eq!(keys, ["apiKey", "password", "fields[3]", "fields[4]"]);
    assert!(!message.contains("synthetic-secret-3f9a"));
    assert!(message.contains("apiKey"), "message: {message}");
    assert!(message.contains("password"), "message: {message}");
    assert!(message.contains("fields[3]"), "message: {message}");
    assert!(!message.contains("host"), "message: {message}");
}

#[tokio::test]
async fn create_validation_failure_is_api_error_with_raw_body() {
    let body = r#"[{"propertyName":"BaseUrl","errorMessage":"Unable to connect to indexer","attemptedValue":"https://example.test","severity":"error"}]"#;
    let memory = memory();
    memory.respond_with(
        Method::POST,
        "/api/v3/{kind}",
        Canned::text(400, body).header("content-type", "application/json"),
    );

    let indexer = serde_json::from_value(new_provider_json("apiKey", "apiKey")).unwrap();
    let err = client_for(&memory)
        .providers::<sonarr_core::client::providers::Indexer>()
        .create(indexer, sonarr_core::models::ForceSave::No)
        .await
        .unwrap_err();
    let Error::Api(api) = err else {
        panic!("unexpected error: {err:?}");
    };
    let (status, message) = (api.status(), api.message().to_owned());
    assert_eq!(status, 400);
    assert_eq!(message, body);
    assert_eq!(only_request(&memory).path, "/api/v3/indexer");
}

#[tokio::test]
async fn update_keeps_unknown_top_level_fields() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/{kind}/{id}",
        200,
        provider_json(5, "password", "password"),
    );
    memory.respond(
        Method::PUT,
        "/api/v3/{kind}/{id}",
        202,
        provider_json(5, "password", "password"),
    );

    let client = client_for(&memory);
    let fetched = client
        .providers::<sonarr_core::client::providers::DownloadClient>()
        .get(id(5))
        .await
        .unwrap();
    client
        .providers::<sonarr_core::client::providers::DownloadClient>()
        .update(fetched, sonarr_core::models::ForceSave::No)
        .await
        .unwrap();
    let put = memory.requests().pop().unwrap();
    assert_eq!(
        (put.method.clone(), put.path.as_str()),
        (Method::PUT, "/api/v3/downloadclient/5")
    );
    assert_eq!(json_body(&put)["futureSetting"], 7);
}

/// Expects `memory`'s one request to be a `method` to `path` with `body`.
fn assert_only_request(memory: &InMemory, method: Method, path: &str, body: serde_json::Value) {
    let request = only_request(memory);
    assert_eq!((request.method, request.path.as_str()), (method, path));
    assert_eq!(request.body, RecordedBody::Json(body));
}

#[tokio::test]
async fn indexer_bulk_edit_sends_camel_case_body_and_parses_the_array() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/{kind}/bulk",
        202,
        serde_json::json!([
            provider_json(1, "apiKey", "apiKey"),
            provider_json(2, "apiKey", "apiKey")
        ]),
    );

    let edit = ProviderBulkEdit::new(
        Ids::new("ids", ids([1, 2])).unwrap(),
        TagEdit::new(Some(ids([5])), Some(ApplyTags::Replace)).unwrap(),
        IndexerBulkResource {
            enable_rss: Some(false),
            season_search_maximum_single_episode_age: Some(30),
            ..IndexerBulkResource::default()
        },
    )
    .unwrap();
    let updated = client_for(&memory)
        .providers::<sonarr_core::client::providers::Indexer>()
        .bulk_edit(edit)
        .await
        .unwrap();
    let ids: Vec<_> = updated.iter().map(|i| i.id).collect();
    assert_eq!(ids, vec![Some(id(1)), Some(id(2))]);
    assert_only_request(
        &memory,
        Method::PUT,
        "/api/v3/indexer/bulk",
        serde_json::json!({
            "ids": [1, 2],
            "tags": [5],
            "applyTags": "replace",
            "enableRss": false,
            "seasonSearchMaximumSingleEpisodeAge": 30
        }),
    );
}

#[tokio::test]
async fn download_client_bulk_edit_sends_camel_case_body_and_parses_the_array() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/{kind}/bulk",
        202,
        serde_json::json!([provider_json(3, "password", "password")]),
    );

    let edit = ProviderBulkEdit::new(
        Ids::new("ids", ids([3])).unwrap(),
        TagEdit::new(Some(ids([5])), Some(ApplyTags::Add)).unwrap(),
        DownloadClientBulkResource {
            remove_completed_downloads: Some(true),
            ..DownloadClientBulkResource::default()
        },
    )
    .unwrap();
    let updated = client_for(&memory)
        .providers::<sonarr_core::client::providers::DownloadClient>()
        .bulk_edit(edit)
        .await
        .unwrap();
    assert_eq!(updated.len(), 1);
    assert_eq!(updated[0].id, Some(id(3)));
    assert_only_request(
        &memory,
        Method::PUT,
        "/api/v3/downloadclient/bulk",
        serde_json::json!({
            "ids": [3],
            "tags": [5],
            "applyTags": "add",
            "removeCompletedDownloads": true
        }),
    );
}

#[tokio::test]
async fn import_list_bulk_edit_sends_camel_case_body_and_parses_the_array() {
    let memory = memory();
    memory.respond(
        Method::PUT,
        "/api/v3/{kind}/bulk",
        202,
        serde_json::json!([
            provider_json(4, "apiKey", "apiKey"),
            provider_json(6, "apiKey", "apiKey")
        ]),
    );

    let edit = ProviderBulkEdit::new(
        Ids::new("ids", ids([4, 6])).unwrap(),
        TagEdit::new(Some(ids([5])), Some(ApplyTags::Remove)).unwrap(),
        ImportListBulkResource {
            enable_automatic_add: Some(false),
            root_folder_path: Some("/tv".to_string()),
            quality_profile_id: Some(id(2)),
            ..ImportListBulkResource::default()
        },
    )
    .unwrap();
    let updated = client_for(&memory)
        .providers::<sonarr_core::client::providers::ImportList>()
        .bulk_edit(edit)
        .await
        .unwrap();
    let ids: Vec<_> = updated.iter().map(|l| l.id).collect();
    assert_eq!(ids, vec![Some(id(4)), Some(id(6))]);
    assert_only_request(
        &memory,
        Method::PUT,
        "/api/v3/importlist/bulk",
        serde_json::json!({
            "ids": [4, 6],
            "tags": [5],
            "applyTags": "remove",
            "enableAutomaticAdd": false,
            "rootFolderPath": "/tv",
            "qualityProfileId": 2
        }),
    );
}

/// Bulk-deletes `ids` of provider kind `K` and expects one DELETE to `path`
/// carrying only those ids.
#[expect(
    clippy::unwrap_used,
    reason = "the in-memory server answers the delete with an empty 200"
)]
async fn assert_bulk_delete<K>(values: Vec<i32>, path: &str)
where
    K: sonarr_core::client::providers::BulkProviderKind,
    K::Id: TryFrom<i32, Error = Error>,
{
    let memory = memory();
    memory.respond_with(Method::DELETE, "/api/v3/{kind}/bulk", Canned::text(200, ""));

    client_for(&memory)
        .providers::<K>()
        .bulk_delete(values.iter().copied().map(id).collect())
        .await
        .unwrap();
    assert_only_request(
        &memory,
        Method::DELETE,
        path,
        serde_json::json!({ "ids": values }),
    );
}

#[tokio::test]
async fn indexer_bulk_delete_sends_only_ids() {
    assert_bulk_delete::<sonarr_core::client::providers::Indexer>(
        vec![1, 2],
        "/api/v3/indexer/bulk",
    )
    .await;
}

#[tokio::test]
async fn download_client_bulk_delete_sends_only_ids() {
    assert_bulk_delete::<sonarr_core::client::providers::DownloadClient>(
        vec![3],
        "/api/v3/downloadclient/bulk",
    )
    .await;
}

#[tokio::test]
async fn import_list_bulk_delete_sends_only_ids() {
    assert_bulk_delete::<sonarr_core::client::providers::ImportList>(
        vec![4, 6],
        "/api/v3/importlist/bulk",
    )
    .await;
}

#[tokio::test]
async fn update_sending_the_mask_for_a_user_name_is_refused() {
    let memory = memory();
    let mut stored = fixture("v3", "provider_with_secret");
    stored["fields"] = serde_json::json!([
        {"name": "username", "value": "synthetic-user-3f9a", "privacy": "userName"},
        {"name": "password", "value": "********", "privacy": "password"}
    ]);
    memory.respond(Method::GET, "/api/v3/{kind}/{id}", 200, stored);
    memory.respond_with(Method::PUT, "/api/v3/{kind}/{id}", Canned::text(202, ""));

    let client = client_for(&memory);
    let providers = client.providers::<sonarr_core::client::providers::DownloadClient>();
    let mut fetched = providers.get(id(5)).await.unwrap();
    present(&mut fetched);
    let err = providers
        .update(fetched, sonarr_core::models::ForceSave::No)
        .await
        .unwrap_err();
    assert_eq!(
        calls(&memory),
        [
            call(Method::GET, "/api/v3/downloadclient/5"),
            call(Method::GET, "/api/v3/downloadclient/5")
        ]
    );
    let Error::InvalidInput { field, message } = err else {
        panic!("unexpected error: {err:?}");
    };
    assert_eq!(field, "username");
    assert!(!message.contains("synthetic-user"), "message: {message}");
}
