use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sonarr_catalog::ops::providers::{self, BulkFamily, Family};
use sonarr_core::client::providers::{DownloadClient, ImportList, Indexer, Metadata, Notification};
use sonarr_core::models::{ApplyTags, ForceSave, ForceTest};
use sonarr_core::requests::{Ids, ProviderBulkEdit, TagEdit};

use super::harness::{Row, delete, from_json, get, id, post, put, row};

pub(crate) fn rows() -> Vec<Row> {
    let mut rows = Vec::new();
    rows.extend(family::<Indexer>("indexer"));
    rows.extend(bulk::<Indexer>("indexer", &json!({"priority": 10})));
    rows.extend(family::<DownloadClient>("downloadclient"));
    rows.extend(bulk::<DownloadClient>(
        "downloadclient",
        &json!({"removeFailedDownloads": true}),
    ));
    rows.extend(family::<Notification>("notification"));
    rows.extend(family::<ImportList>("importlist"));
    rows.extend(bulk::<ImportList>(
        "importlist",
        &json!({"enableAutomaticAdd": false}),
    ));
    rows.extend(family::<Metadata>("metadata"));
    rows.extend(any_kind());
    rows
}

/// The provider operations across every kind, each with one kind's
/// parameters.
#[expect(clippy::unwrap_used, reason = "the sample bulk edit is valid")]
fn any_kind() -> Vec<Row> {
    use providers::{AnyBulkKind, AnyKind, BulkKinded, Kinded, any};

    let stored = json!({"id": 21, "name": "Primary", "implementation": "Slack"});
    let edit = ProviderBulkEdit::<ImportList>::new(
        Ids::new("ids", vec![id(4)]).unwrap(),
        None,
        from_json(&json!({"enableAutomaticAdd": true})),
    )
    .unwrap();
    vec![
        row::<AnyKind<any::List>>(
            Kinded::Indexer(()),
            [get("/api/v3/{kind}").at("/api/v3/indexer").list()],
        ),
        row::<AnyKind<any::Get>>(
            Kinded::DownloadClient(id(3)),
            [get("/api/v3/{kind}/{id}").at("/api/v3/downloadclient/3")],
        ),
        row::<AnyKind<any::Schema>>(
            Kinded::ImportList(None),
            [get("/api/v3/{kind}/schema")
                .at("/api/v3/importlist/schema")
                .list()],
        ),
        row::<AnyKind<any::Create>>(
            Kinded::Notification((from_json(&stored), ForceSave::No)),
            [post("/api/v3/{kind}")
                .at("/api/v3/notification")
                .json(json!({"name": "Primary", "implementation": "Slack"}))],
        ),
        row::<AnyKind<any::Update>>(
            Kinded::Metadata((from_json(&stored), ForceSave::No)),
            [put("/api/v3/{kind}/{id}")
                .at("/api/v3/metadata/21")
                .json(stored.clone())],
        ),
        row::<AnyKind<any::Test>>(
            Kinded::Indexer((id(21), ForceTest::No)),
            [
                get("/api/v3/{kind}/{id}")
                    .at("/api/v3/indexer/21")
                    .reply(stored.clone()),
                post("/api/v3/{kind}/test")
                    .at("/api/v3/indexer/test")
                    .json(stored),
            ],
        ),
        row::<AnyKind<any::TestAll>>(
            Kinded::Notification(()),
            [
                post("/api/v3/{kind}/testall")
                    .at("/api/v3/notification/testall")
                    .reply(json!([{"id": 2, "isValid": false}])),
                get("/api/v3/{kind}").at("/api/v3/notification").list(),
            ],
        ),
        row::<AnyKind<any::Delete>>(
            Kinded::Metadata(id(9)),
            [delete("/api/v3/{kind}/{id}").at("/api/v3/metadata/9")],
        ),
        row::<AnyBulkKind<any::BulkEdit>>(
            BulkKinded::ImportList(edit),
            [put("/api/v3/{kind}/bulk")
                .at("/api/v3/importlist/bulk")
                .json(json!({"ids": [4], "enableAutomaticAdd": true}))
                .list()],
        ),
        row::<AnyBulkKind<any::BulkDelete>>(
            BulkKinded::DownloadClient(vec![id(6)]),
            [delete("/api/v3/{kind}/bulk")
                .at("/api/v3/downloadclient/bulk")
                .json(json!({"ids": [6]}))],
        ),
    ]
}

/// The shared operations of provider kind `K`, served under
/// `/api/v3/{kind}`.
fn family<K: Family>(kind: &str) -> Vec<Row> {
    let at = |rest: &str| format!("/api/v3/{kind}{rest}");
    let stored = json!({"id": 21, "name": "Primary", "implementation": "Newznab"});
    let unsaved = json!({"name": "Primary", "implementation": "Newznab"});
    vec![
        row::<providers::List<K>>((), [get("/api/v3/{kind}").at(&at("")).list()]),
        row::<providers::Get<K>>(id(21), [get("/api/v3/{kind}/{id}").at(&at("/21"))]),
        row::<providers::Schema<K>>(
            None,
            [get("/api/v3/{kind}/schema").at(&at("/schema")).list()],
        ),
        row::<providers::Create<K>>(
            (from_json(&stored), ForceSave::Yes),
            [post("/api/v3/{kind}")
                .at(&at(""))
                .query(&[("forceSave", "true")])
                .json(unsaved)],
        ),
        row::<providers::Update<K>>(
            (from_json(&stored), ForceSave::No),
            [put("/api/v3/{kind}/{id}")
                .at(&at("/21"))
                .json(stored.clone())],
        ),
        row::<providers::Test<K>>(
            (id(21), ForceTest::Yes),
            [
                get("/api/v3/{kind}/{id}")
                    .at(&at("/21"))
                    .reply(stored.clone()),
                post("/api/v3/{kind}/test")
                    .at(&at("/test"))
                    .query(&[("forceTest", "true")])
                    .json(stored),
            ],
        ),
        row::<providers::TestAll<K>>(
            (),
            [
                post("/api/v3/{kind}/testall")
                    .at(&at("/testall"))
                    .reply(json!([{"id": 21, "isValid": true}])),
                get("/api/v3/{kind}")
                    .at(&at(""))
                    .reply(json!([{"id": 21, "name": "Primary"}])),
            ],
        ),
        row::<providers::Delete<K>>(id(21), [delete("/api/v3/{kind}/{id}").at(&at("/21"))]),
    ]
}

/// The bulk operations of provider kind `K`, editing `fields`.
#[expect(clippy::unwrap_used, reason = "the sample bulk edit is valid")]
fn bulk<K>(kind: &str, fields: &Value) -> Vec<Row>
where
    K: BulkFamily<BulkEdit: DeserializeOwned>,
{
    let at = format!("/api/v3/{kind}/bulk");
    let edit = ProviderBulkEdit::<K>::new(
        Ids::new("ids", vec![id(21), id(22)]).unwrap(),
        TagEdit::new(Some(vec![id(3)]), Some(ApplyTags::Replace)).unwrap(),
        from_json(fields),
    )
    .unwrap();
    let mut body = json!({"ids": [21, 22], "tags": [3], "applyTags": "replace"});
    if let (Some(body), Some(fields)) = (body.as_object_mut(), fields.as_object()) {
        body.extend(fields.clone());
    }
    vec![
        row::<providers::BulkEdit<K>>(edit, [put("/api/v3/{kind}/bulk").at(&at).json(body).list()]),
        row::<providers::BulkDelete<K>>(
            vec![id(21), id(22)],
            [delete("/api/v3/{kind}/bulk")
                .at(&at)
                .json(json!({"ids": [21, 22]}))],
        ),
    ]
}
