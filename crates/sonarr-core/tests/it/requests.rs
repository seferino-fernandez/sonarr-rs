//! Constructor and wire contracts for validated requests.

use crate::common::{client_for, id, ids, linked, memory};
use serde_json::{Value, json};
use sonarr_core::requests::*;
use sonarr_core::testing::{Canned, Recorded, RecordedBody};
use sonarr_core::{Error, Method, models};

/// The targets most cases share: order and duplicates are kept.
#[expect(clippy::unwrap_used, reason = "the id list is not empty")]
fn targets<T: TryFrom<i32, Error = Error>>() -> Ids<T> {
    Ids::new("ids", ids([5, 2, 5])).unwrap()
}

#[expect(
    clippy::unwrap_used,
    reason = "a valid request is the assertion failing"
)]
fn invalid<T: std::fmt::Debug>(result: sonarr_core::Result<T>, message: &str) {
    let error = result.unwrap_err();
    assert!(matches!(&error, Error::InvalidInput { message: text, .. } if text == message));
    assert_eq!(error.to_string(), format!("invalid request: {message}"));
}

/// Id lists are nonempty and preserve order and duplicates.
#[test]
fn id_lists_are_nonempty() {
    let series: Ids<models::SeriesId> = targets();
    assert_eq!(series.as_slice(), ids::<models::SeriesId, 3>([5, 2, 5]));
    assert_eq!(series.into_vec(), ids::<models::SeriesId, 3>([5, 2, 5]));
    invalid(
        Ids::<models::EpisodeId>::new("episodes", vec![]),
        "episodes must contain at least one id",
    );
    for id in [0, -1] {
        invalid(
            models::EpisodeId::try_from(id),
            "episode_id must be a positive integer",
        );
    }
}

/// Paging sends only the fields that are set, and refuses a zero page or
/// page size before any request.
#[tokio::test]
async fn paging_sends_set_fields_and_refuses_zero() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/log", 200, json!({"records": []}));
    let client = client_for(&memory);
    let paging = Paging {
        page: Some(2),
        page_size: Some(u32::MAX),
        sort_key: Some("time".into()),
        sort_direction: Some(models::SortDirection::Descending),
    };
    client.logs().list(paging, None).await.unwrap();
    client.logs().list(Paging::default(), None).await.unwrap();
    for (zero, message) in [
        (
            Paging {
                page: Some(0),
                ..Paging::default()
            },
            "page must be at least 1",
        ),
        (
            Paging {
                page_size: Some(0),
                ..Paging::default()
            },
            "page_size must be at least 1",
        ),
    ] {
        invalid(client.logs().list(zero, None).await, message);
    }
    let queries: Vec<_> = memory
        .requests()
        .into_iter()
        .map(|request| {
            assert_eq!(request.path, "/api/v3/log");
            request.query
        })
        .collect();
    let pairs = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|&(name, value)| (name.to_owned(), value.to_owned()))
            .collect()
    };
    assert_eq!(
        queries,
        [
            pairs(&[
                ("page", "2"),
                ("pageSize", "4294967295"),
                ("sortKey", "time"),
                ("sortDirection", "descending"),
            ]),
            Vec::new(),
        ]
    );
}

/// Tags require a mode and nonempty positive ids, and preserve both on the wire.
#[test]
fn tags_are_paired() {
    assert!(TagEdit::new(None, None).unwrap().is_none());
    for (tags, mode) in [(Some(ids([1])), None), (None, Some(models::ApplyTags::Add))] {
        invalid(
            TagEdit::new(tags, mode),
            "tags and apply_tags must be supplied together",
        );
    }
    invalid(
        TagEdit::new(Some(vec![]), Some(models::ApplyTags::Replace)),
        "tags must contain at least one id",
    );
    let tags = TagEdit::new(Some(ids([3, 1, 3])), Some(models::ApplyTags::Remove)).unwrap();
    let edit = SeriesBulkEdit::new(targets(), tags, SeriesEdits::default()).unwrap();
    assert_eq!(
        serde_json::to_value(edit).unwrap(),
        json!({"seriesIds": [5, 2, 5], "tags": [3, 1, 3], "applyTags": "remove"})
    );
}

/// Adding from lookup changes only the four configured fields and checks both profiles.
#[test]
fn add_preserves_lookup() {
    let lookup: models::SeriesResource = serde_json::from_value(json!({
        "id": 5, "title": "Example", "tvdbId": 101, "monitored": true,
        "qualityProfileId": 9, "languageProfileId": 8, "rootFolderPath": "/old", "futureField": "kept"
    })).unwrap();
    for language in [None, Some(7)] {
        let language = language.map(id);
        let add = SeriesAdd::from_lookup(lookup.clone(), id(2), "/tv".into(), language, false);
        let mut expected = lookup.clone();
        expected.quality_profile_id = Some(linked(2));
        expected.root_folder_path = Some("/tv".into());
        expected.language_profile_id = language.map(models::LinkedId::Id);
        expected.monitored = Some(false);
        assert_eq!(
            serde_json::to_value(add).unwrap(),
            serde_json::to_value(expected).unwrap()
        );
    }
}

/// Series edits require a change, validate profiles, and serialize supported edits only.
#[test]
fn series_edits_validate_and_preserve_fields() {
    invalid(
        SeriesBulkEdit::new(targets(), None, SeriesEdits::default()),
        "at least one edit option must be supplied",
    );
    let edit = SeriesBulkEdit::new(
        targets(),
        None,
        SeriesEdits {
            monitored: Some(false),
            monitor_new_items: Some(models::NewItemMonitorTypes::None),
            quality_profile_id: Some(id(4)),
            series_type: Some(models::SeriesTypes::Anime),
            season_folder: Some(false),
            root_folder_path: Some("/tv".into()),
            move_files: true,
        },
    )
    .unwrap();
    assert_eq!(edit.ids(), ids::<_, 3>([5, 2, 5]).as_slice());
    assert_eq!(
        serde_json::to_value(edit).unwrap(),
        json!({
            "seriesIds": [5, 2, 5], "monitored": false, "monitorNewItems": "none", "qualityProfileId": 4,
            "seriesType": "anime", "seasonFolder": false, "rootFolderPath": "/tv", "moveFiles": true
        })
    );
    let move_only = SeriesBulkEdit::new(
        targets(),
        None,
        SeriesEdits {
            move_files: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(move_only).unwrap(),
        json!({"seriesIds": [5, 2, 5], "moveFiles": true})
    );
}

/// Deletion flags serialize only when true, retaining target ids unchanged.
#[test]
fn series_delete_flags_are_true_only() {
    for delete_files in [false, true] {
        for exclusion in [false, true] {
            let delete = SeriesBulkDelete::new(targets(), delete_files.into(), exclusion.into());
            assert_eq!(delete.ids(), ids::<_, 3>([5, 2, 5]).as_slice());
            let mut expected = json!({"seriesIds": [5, 2, 5]});
            if delete_files {
                expected["deleteFiles"] = true.into();
            }
            if exclusion {
                expected["addImportListExclusion"] = true.into();
            }
            assert_eq!(serde_json::to_value(delete).unwrap(), expected);
        }
    }
}

/// Season pass preserves the document, requires positive series ids, and ties ignore flags to monitor.
#[test]
fn season_pass_validates_document() {
    for value in [json!({}), json!({"series": null}), json!({"series": []})] {
        invalid(
            SeasonPass::new(serde_json::from_value(value).unwrap()),
            "season pass must list at least one series",
        );
    }
    for series in [json!({}), json!({"id": 0})] {
        invalid(
            SeasonPass::new(serde_json::from_value(json!({"series": [series]})).unwrap()),
            "every season pass series must have a positive id",
        );
    }
    serde_json::from_value::<models::SeasonPassResource>(json!({"series": [{"id": -1}]}))
        .unwrap_err();
    for flag in ["ignoreEpisodesWithFiles", "ignoreEpisodesWithoutFiles"] {
        for enabled in [false, true] {
            let value = json!({"series": [{"id": 5}], "monitoringOptions": {flag: enabled}});
            invalid(
                SeasonPass::new(serde_json::from_value(value).unwrap()),
                "ignore_episodes_with_files and ignore_episodes_without_files require monitor",
            );
        }
    }
    for options in [
        None,
        Some(
            json!({"monitor": "all", "ignoreEpisodesWithFiles": false, "ignoreEpisodesWithoutFiles": true}),
        ),
    ] {
        let mut value = json!({"series": [{"id": 5, "seasons": [{"seasonNumber": 0, "monitored": false}]}, {"id": 2}], "futureField": 7});
        if let Some(options) = options {
            value["monitoringOptions"] = options;
        }
        let pass = SeasonPass::new(serde_json::from_value(value.clone()).unwrap()).unwrap();
        assert_eq!(pass.series_ids(), ids::<_, 2>([5, 2]).as_slice());
        assert_eq!(serde_json::to_value(pass).unwrap(), value);
    }
}

#[expect(clippy::unwrap_used, reason = "the id literals are positive")]
fn provider_cases<K>(fields: &[(&str, Value)])
where
    K: sonarr_core::client::providers::BulkProviderKind,
    K::BulkEdit: serde::de::DeserializeOwned,
    K::Id: TryFrom<i32, Error = Error>,
{
    invalid(
        ProviderBulkEdit::<K>::new(
            targets(),
            None,
            serde_json::from_value::<K::BulkEdit>(json!({})).unwrap(),
        ),
        "at least one edit option must be supplied",
    );
    for (key, value) in fields {
        let mut expected = json!({*key: value});
        let resource: K::BulkEdit = serde_json::from_value(expected.clone()).unwrap();
        let edit = ProviderBulkEdit::<K>::new(targets(), None, resource).unwrap();
        assert_eq!(edit.ids(), ids::<_, 3>([5, 2, 5]).as_slice());
        expected
            .as_object_mut()
            .unwrap()
            .insert("ids".into(), json!([5, 2, 5]));
        assert_eq!(serde_json::to_value(edit).unwrap(), expected);
    }
    for (key, value) in [
        ("ids", json!([1])),
        ("tags", json!([2])),
        ("applyTags", json!("add")),
    ] {
        invalid(
            ProviderBulkEdit::<K>::new(
                targets(),
                None,
                serde_json::from_value::<K::BulkEdit>(json!({key: value})).unwrap(),
            ),
            "set ids, tags and apply_tags through ProviderBulkEdit::new, not on the resource",
        );
    }
    let tags = TagEdit::new(Some(ids([7, 3])), Some(models::ApplyTags::Replace)).unwrap();
    let edit = ProviderBulkEdit::<K>::new(
        targets(),
        tags,
        serde_json::from_value::<K::BulkEdit>(json!({})).unwrap(),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(edit).unwrap(),
        json!({"ids": [5, 2, 5], "tags": [7, 3], "applyTags": "replace"})
    );
}

/// Every supported provider edit field counts as a change, with shared targets and tags enforced.
#[test]
fn provider_edits_share_validation() {
    provider_cases::<sonarr_core::client::providers::Indexer>(&[
        ("enableRss", json!(false)),
        ("enableAutomaticSearch", json!(true)),
        ("enableInteractiveSearch", json!(false)),
        ("priority", json!(10)),
    ]);
    provider_cases::<sonarr_core::client::providers::DownloadClient>(&[
        ("enable", json!(false)),
        ("priority", json!(20)),
        ("removeCompletedDownloads", json!(true)),
        ("removeFailedDownloads", json!(false)),
    ]);
    provider_cases::<sonarr_core::client::providers::ImportList>(&[
        ("enableAutomaticAdd", json!(false)),
        ("rootFolderPath", json!("/tv")),
        ("qualityProfileId", json!(3)),
    ]);
}

/// Manual-import mapping preserves mapped fields and identifies an invalid item's index.
#[test]
fn manual_import_mapping() {
    let item = json!({"path": "/downloads/show.mkv", "seriesId": 5, "episodeIds": [3, 4], "releaseGroup": "group"});
    let expected = models::ManualImportFile::from_item(item.clone()).unwrap();
    assert_eq!(
        manual_import_files(vec![item.clone()]).unwrap(),
        vec![expected]
    );
    assert_eq!(
        manual_import_files(vec![]).unwrap(),
        [] as [models::ManualImportFile; 0]
    );
    let bad = json!({"path": "sentinel-path", "seriesId": "sentinel-id"});
    invalid(
        manual_import_files(vec![item, bad]),
        "invalid manual-import item 1: the JSON data does not match the expected type",
    );
}

/// Setting monitoring performs GET then PUT with the fetched document and no moveFiles query.
#[tokio::test]
async fn monitor_fetches_and_updates() {
    let memory = memory();
    memory.respond(
        Method::GET,
        "/api/v3/series/{id}",
        200,
        json!({"id": 5, "title": "Example", "monitored": true, "futureField": 7}),
    );
    let expected = json!({"id": 5, "title": "Example", "monitored": false, "futureField": 7});
    memory.respond(Method::PUT, "/api/v3/series/{id}", 200, expected.clone());
    assert_eq!(
        client_for(&memory)
            .series()
            .set_monitored(id(5), false)
            .await
            .unwrap()
            .monitored,
        Some(false)
    );
    let [get, put] = <[Recorded; 2]>::try_from(memory.requests()).unwrap();
    assert_eq!(
        (get.method, get.path.as_str()),
        (Method::GET, "/api/v3/series/5")
    );
    assert_eq!(
        (put.method, put.path.as_str()),
        (Method::PUT, "/api/v3/series/5")
    );
    assert!(
        !put.query.iter().any(|(name, _)| name == "moveFiles"),
        "{:?}",
        put.query
    );
    assert_eq!(put.body, RecordedBody::Json(expected));
}

/// False editor action flags are absent on the wire for edits and deletions.
#[tokio::test]
async fn editor_wire_omits_false_flags() {
    let memory = memory();
    memory.respond_with(Method::PUT, "/api/v3/series/editor", Canned::text(202, ""));
    memory.respond_with(
        Method::DELETE,
        "/api/v3/series/editor",
        Canned::text(200, ""),
    );
    let client = client_for(&memory);
    client
        .series()
        .bulk_edit(
            SeriesBulkEdit::new(
                targets(),
                None,
                SeriesEdits {
                    monitored: Some(false),
                    ..Default::default()
                },
            )
            .unwrap(),
        )
        .await
        .unwrap();
    client
        .series()
        .bulk_delete(SeriesBulkDelete::new(
            targets(),
            models::DeleteFiles::No,
            models::AddImportListExclusion::No,
        ))
        .await
        .unwrap();
    let sent: Vec<_> = memory
        .requests()
        .into_iter()
        .map(|r| (r.method, r.path, r.body))
        .collect();
    assert_eq!(
        sent,
        [
            (
                Method::PUT,
                "/api/v3/series/editor".to_owned(),
                RecordedBody::Json(json!({"seriesIds": [5, 2, 5], "monitored": false})),
            ),
            (
                Method::DELETE,
                "/api/v3/series/editor".to_owned(),
                RecordedBody::Json(json!({"seriesIds": [5, 2, 5]})),
            ),
        ]
    );
}
