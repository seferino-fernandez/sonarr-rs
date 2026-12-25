//! Typed error contracts at the HTTP boundary.

use crate::common::{client_for, id, memory, only_request};
use sonarr_core::testing::Canned;
use sonarr_core::{Error, Method, models};

macro_rules! by_id {
    ($name:ident, $kind:literal, $method:ident, $route:literal, $path:literal, ($($args:expr),*)) => {
        by_id!($name, $kind, $method, $route, $path, ($($args),*), $name);
    };
    ($name:ident, $kind:literal, $method:ident, $route:literal, $path:literal, ($($args:expr),*), $($call:tt)+) => {
        #[tokio::test]
        async fn $name() {
            for status in [404, 500] {
                let memory = memory();
                memory.respond_with(Method::$method, $route, Canned::text(status, "server body"));
                let error = client_for(&memory).$($call)+($($args),*).await.unwrap_err();
                let request = only_request(&memory);
                assert_eq!((request.method, request.path.as_str()), (Method::$method, $path));
                if status == 404 {
                    assert!(error.is_not_found());
                    assert_eq!(error.to_string(), concat!($kind, " 5 not found."));
                    assert!(matches!(error, Error::NotFound { kind: $kind, ref id, .. } if id == "5"), "{error:?}");
                } else {
                    assert!(!error.is_not_found());
                    assert!(matches!(error, Error::Api(ref api) if api.status() == 500 && api.message() == "server body"), "{error:?}");
                }
            }
        }
    };
}

/// Asserts every case was refused locally with `Error::InvalidInput`.
#[expect(
    clippy::unwrap_used,
    reason = "a valid request is the assertion failing"
)]
fn assert_invalid_requests<const N: usize>(cases: [(&str, Result<(), Error>); N]) {
    for (site, result) in cases {
        let error = result.unwrap_err();
        assert!(
            matches!(error, Error::InvalidInput { .. }),
            "{site}: {error:?}"
        );
    }
}

#[tokio::test]
async fn local_refusals_send_no_requests() {
    use sonarr_core::client::HistoryQuery;
    use sonarr_core::requests::Paging;
    let memory = memory();
    let client = client_for(&memory);
    assert_invalid_requests([
        (
            "require_id",
            client
                .episode_files()
                .update(models::EpisodeFileResource::default())
                .await
                .map(drop),
        ),
        (
            "config_id",
            client
                .settings::<sonarr_core::client::settings::Naming>()
                .update(models::NamingConfigResource::default())
                .await
                .map(drop),
        ),
        (
            "episode file bulk update",
            client.episode_files().bulk_edit(vec![]).await.map(drop),
        ),
        (
            "episode file bulk delete",
            client.episode_files().bulk_delete(vec![]).await,
        ),
        (
            "history event code",
            client
                .history()
                .list(
                    Paging::default(),
                    HistoryQuery {
                        event_types: vec![models::EpisodeHistoryEventType::Other("future".into())],
                        ..HistoryQuery::default()
                    },
                )
                .await
                .map(drop),
        ),
    ]);
    assert_eq!(memory.requests(), []);
}

#[tokio::test]
async fn local_input_refusals_send_no_requests() {
    let memory = memory();
    let client = client_for(&memory);
    assert_invalid_requests([
        (
            "manual import",
            client
                .manual_import()
                .run(vec![], models::ImportMode::Move)
                .await
                .map(drop),
        ),
        (
            "command name",
            sonarr_core::requests::CommandRequest::new(
                "RssSync",
                Some(
                    serde_json::json!({"name": "Other"})
                        .as_object()
                        .unwrap()
                        .clone(),
                ),
            )
            .map(drop),
        ),
        (
            "parse title",
            client.releases().parse(" ", None).await.map(drop),
        ),
        (
            "custom format bulk edit",
            client
                .custom_formats()
                .bulk_edit(vec![], false)
                .await
                .map(drop),
        ),
        (
            "custom format bulk delete",
            client.custom_formats().bulk_delete(vec![]).await,
        ),
    ]);
    assert_eq!(memory.requests(), []);
}

#[tokio::test]
async fn unscoped_404_remains_api() {
    let memory = memory();
    memory.respond_with(Method::GET, "/{path}", Canned::text(404, "missing"));
    let error = client_for(&memory)
        .request(Method::GET, ["api", "v3", "tag", "5"])
        .send::<serde_json::Value>()
        .await
        .unwrap_err();
    assert_eq!(only_request(&memory).path, "/api/v3/tag/5");
    assert!(error.is_not_found());
    assert!(
        matches!(error, Error::Api(ref api) if api.status() == 404 && api.message() == "missing")
    );
    let partial = Error::PartialBulkDelete {
        deleted_ids: vec![1],
        source: Box::new(error),
    };
    assert!(!partial.is_not_found());
}

macro_rules! provider_post_404 {
    ($name:ident, $marker:ty, $kind:literal, $segment:literal) => {
        #[tokio::test]
        async fn $name() {
            let memory = memory();
            memory.respond(Method::GET, "/api/v3/{kind}/{id}", 200, serde_json::json!({"id": 5}));
            memory.respond_with(Method::POST, "/api/v3/{kind}/test", Canned::text(404, ""));
            let error = client_for(&memory).providers::<$marker>().test(id(5), sonarr_core::models::ForceTest::No).await.unwrap_err();
            let sent: Vec<_> = memory.requests().into_iter().map(|r| (r.method, r.path)).collect();
            assert_eq!(sent, [
                (Method::GET, concat!("/api/v3/", $segment, "/5").to_owned()),
                (Method::POST, concat!("/api/v3/", $segment, "/test").to_owned()),
            ]);
            assert!(matches!(error, Error::NotFound { kind: $kind, ref id, .. } if id == "5"), "{error:?}");
        }
    };
}
provider_post_404!(
    indexer_test_post,
    sonarr_core::client::providers::Indexer,
    "Indexer",
    "indexer"
);
provider_post_404!(
    download_client_test_post,
    sonarr_core::client::providers::DownloadClient,
    "Download client",
    "downloadclient"
);
provider_post_404!(
    notification_test_post,
    sonarr_core::client::providers::Notification,
    "Notification",
    "notification"
);
provider_post_404!(
    import_list_test_post,
    sonarr_core::client::providers::ImportList,
    "Import list",
    "importlist"
);

by_id!(
    series_get,
    "Series",
    GET,
    "/api/v3/series/{id}",
    "/api/v3/series/5",
    (id(5), None),
    series().get_with
);
by_id!(
    series_update,
    "Series",
    PUT,
    "/api/v3/series/{id}",
    "/api/v3/series/5",
    (
        id(5),
        serde_json::from_value::<models::SeriesResource>(serde_json::json!({"id": 5})).unwrap(),
        None
    ),
    series().update
);
by_id!(
    series_delete,
    "Series",
    DELETE,
    "/api/v3/series/{id}",
    "/api/v3/series/5",
    (
        id(5),
        models::DeleteFiles::No,
        models::AddImportListExclusion::No
    ),
    series().delete
);
by_id!(
    series_rename_preview,
    "Series",
    GET,
    "/api/v3/rename",
    "/api/v3/rename",
    (id(5), None),
    series().rename_preview
);
by_id!(
    episode_get,
    "Episode",
    GET,
    "/api/v3/episode/{id}",
    "/api/v3/episode/5",
    (id(5)),
    episodes().get
);
by_id!(
    episode_file_get,
    "Episode file",
    GET,
    "/api/v3/episodefile/{id}",
    "/api/v3/episodefile/5",
    (id(5)),
    episode_files().get
);
by_id!(
    episode_file_delete,
    "Episode file",
    DELETE,
    "/api/v3/episodefile/{id}",
    "/api/v3/episodefile/5",
    (id(5)),
    episode_files().delete
);
by_id!(
    episode_file_update,
    "Episode file",
    PUT,
    "/api/v3/episodefile/{id}",
    "/api/v3/episodefile/5",
    (serde_json::from_value::<models::EpisodeFileResource>(serde_json::json!({"id": 5})).unwrap()),
    episode_files().update
);
by_id!(
    quality_profile_get,
    "Quality profile",
    GET,
    "/api/v3/qualityprofile/{id}",
    "/api/v3/qualityprofile/5",
    (id(5)),
    quality_profiles().get
);
by_id!(
    quality_profile_delete,
    "Quality profile",
    DELETE,
    "/api/v3/qualityprofile/{id}",
    "/api/v3/qualityprofile/5",
    (id(5)),
    quality_profiles().delete
);
by_id!(
    quality_profile_update,
    "Quality profile",
    PUT,
    "/api/v3/qualityprofile/{id}",
    "/api/v3/qualityprofile/5",
    (serde_json::from_value::<models::QualityProfileResource>(serde_json::json!({"id": 5}))
        .unwrap()),
    quality_profiles().update
);
by_id!(
    language_profile_get,
    "Language profile",
    GET,
    "/api/v3/languageprofile/{id}",
    "/api/v3/languageprofile/5",
    (id(5)),
    language_profiles().get
);
by_id!(
    quality_definition_get,
    "Quality definition",
    GET,
    "/api/v3/qualitydefinition/{id}",
    "/api/v3/qualitydefinition/5",
    (id(5)),
    quality_definitions().get
);
by_id!(
    quality_definition_set,
    "Quality definition",
    PUT,
    "/api/v3/qualitydefinition/{id}",
    "/api/v3/qualitydefinition/5",
    (serde_json::from_value::<models::QualityDefinitionResource>(serde_json::json!({"id": 5}))
        .unwrap()),
    quality_definitions().update
);
by_id!(
    delay_profile_get,
    "Delay profile",
    GET,
    "/api/v3/delayprofile/{id}",
    "/api/v3/delayprofile/5",
    (id(5)),
    delay_profiles().get
);
by_id!(
    delay_profile_delete,
    "Delay profile",
    DELETE,
    "/api/v3/delayprofile/{id}",
    "/api/v3/delayprofile/5",
    (id(5)),
    delay_profiles().delete
);
by_id!(
    delay_profile_reorder,
    "Delay profile",
    PUT,
    "/api/v3/delayprofile/reorder/{id}",
    "/api/v3/delayprofile/reorder/5",
    (id(5), None),
    delay_profiles().reorder
);
by_id!(
    delay_profile_update,
    "Delay profile",
    PUT,
    "/api/v3/delayprofile/{id}",
    "/api/v3/delayprofile/5",
    (serde_json::from_value::<models::DelayProfileResource>(serde_json::json!({"id": 5})).unwrap()),
    delay_profiles().update
);
by_id!(
    release_profile_get,
    "Release profile",
    GET,
    "/api/v3/releaseprofile/{id}",
    "/api/v3/releaseprofile/5",
    (id(5)),
    release_profiles().get
);
by_id!(
    release_profile_delete,
    "Release profile",
    DELETE,
    "/api/v3/releaseprofile/{id}",
    "/api/v3/releaseprofile/5",
    (id(5)),
    release_profiles().delete
);
by_id!(
    release_profile_update,
    "Release profile",
    PUT,
    "/api/v3/releaseprofile/{id}",
    "/api/v3/releaseprofile/5",
    (serde_json::from_value::<models::ReleaseProfileResource>(serde_json::json!({"id": 5}))
        .unwrap()),
    release_profiles().update
);
by_id!(
    root_folder_get,
    "Root folder",
    GET,
    "/api/v3/rootfolder/{id}",
    "/api/v3/rootfolder/5",
    (id(5)),
    root_folders().get
);
by_id!(
    root_folder_delete,
    "Root folder",
    DELETE,
    "/api/v3/rootfolder/{id}",
    "/api/v3/rootfolder/5",
    (id(5)),
    root_folders().delete
);
by_id!(
    tag_get,
    "Tag",
    GET,
    "/api/v3/tag/{id}",
    "/api/v3/tag/5",
    (id(5)),
    tags().get
);
by_id!(
    tag_update,
    "Tag",
    PUT,
    "/api/v3/tag/{id}",
    "/api/v3/tag/5",
    (serde_json::from_value::<models::TagResource>(serde_json::json!({"id": 5, "label": "label"}))
        .unwrap()),
    tags().update
);
by_id!(
    tag_delete,
    "Tag",
    DELETE,
    "/api/v3/tag/{id}",
    "/api/v3/tag/5",
    (id(5)),
    tags().delete
);
by_id!(
    tag_detail,
    "Tag",
    GET,
    "/api/v3/tag/detail/{id}",
    "/api/v3/tag/detail/5",
    (id(5)),
    tags().detail
);
by_id!(
    backup_delete,
    "Backup",
    DELETE,
    "/api/v3/system/backup/{id}",
    "/api/v3/system/backup/5",
    (id(5)),
    backups().delete
);
by_id!(
    backup_restore,
    "Backup",
    POST,
    "/api/v3/system/backup/restore/{id}",
    "/api/v3/system/backup/restore/5",
    (id(5)),
    backups().restore
);
by_id!(
    queue_remove,
    "Queue item",
    DELETE,
    "/api/v3/queue/{id}",
    "/api/v3/queue/5",
    (
        id(5),
        sonarr_core::client::QueueRemoval {
            remove_from_client: Some(models::RemoveFromClient::No),
            blocklist: models::Blocklist::No,
            skip_redownload: models::SkipRedownload::No,
            change_category: None,
        }
    ),
    queue().delete
);
by_id!(
    queue_grab,
    "Queue item",
    POST,
    "/api/v3/queue/grab/{id}",
    "/api/v3/queue/grab/5",
    (id(5)),
    queue().grab
);
by_id!(
    history_retry,
    "History item",
    POST,
    "/api/v3/history/failed/{id}",
    "/api/v3/history/failed/5",
    (id(5)),
    history().retry
);
by_id!(
    blocklist_remove,
    "Blocklist item",
    DELETE,
    "/api/v3/blocklist/{id}",
    "/api/v3/blocklist/5",
    (id(5)),
    blocklist().delete
);
by_id!(
    command_get,
    "Command",
    GET,
    "/api/v3/command/{id}",
    "/api/v3/command/5",
    (id(5)),
    commands().get
);
by_id!(
    command_cancel,
    "Command",
    DELETE,
    "/api/v3/command/{id}",
    "/api/v3/command/5",
    (id(5)),
    commands().cancel
);
by_id!(
    task_get,
    "Task",
    GET,
    "/api/v3/system/task/{id}",
    "/api/v3/system/task/5",
    (id(5)),
    system().task
);
by_id!(
    indexer_get,
    "Indexer",
    GET,
    "/api/v3/{kind}/{id}",
    "/api/v3/indexer/5",
    (id(5)),
    providers::<sonarr_core::client::providers::Indexer>().get
);
by_id!(
    indexer_delete,
    "Indexer",
    DELETE,
    "/api/v3/{kind}/{id}",
    "/api/v3/indexer/5",
    (id(5)),
    providers::<sonarr_core::client::providers::Indexer>().delete
);
by_id!(
    indexer_update,
    "Indexer",
    PUT,
    "/api/v3/{kind}/{id}",
    "/api/v3/indexer/5",
    (
        serde_json::from_value::<models::IndexerResource>(serde_json::json!({"id": 5})).unwrap(),
        models::ForceSave::No
    ),
    providers::<sonarr_core::client::providers::Indexer>().update
);
by_id!(
    indexer_test,
    "Indexer",
    GET,
    "/api/v3/{kind}/{id}",
    "/api/v3/indexer/5",
    (id(5), models::ForceTest::No),
    providers::<sonarr_core::client::providers::Indexer>().test
);
by_id!(
    download_client_get,
    "Download client",
    GET,
    "/api/v3/{kind}/{id}",
    "/api/v3/downloadclient/5",
    (id(5)),
    providers::<sonarr_core::client::providers::DownloadClient>().get
);
by_id!(
    download_client_delete,
    "Download client",
    DELETE,
    "/api/v3/{kind}/{id}",
    "/api/v3/downloadclient/5",
    (id(5)),
    providers::<sonarr_core::client::providers::DownloadClient>().delete
);
by_id!(
    download_client_update,
    "Download client",
    PUT,
    "/api/v3/{kind}/{id}",
    "/api/v3/downloadclient/5",
    (
        serde_json::from_value::<models::DownloadClientResource>(serde_json::json!({"id": 5}))
            .unwrap(),
        models::ForceSave::No
    ),
    providers::<sonarr_core::client::providers::DownloadClient>().update
);
by_id!(
    download_client_test,
    "Download client",
    GET,
    "/api/v3/{kind}/{id}",
    "/api/v3/downloadclient/5",
    (id(5), models::ForceTest::No),
    providers::<sonarr_core::client::providers::DownloadClient>().test
);
by_id!(
    notification_get,
    "Notification",
    GET,
    "/api/v3/{kind}/{id}",
    "/api/v3/notification/5",
    (id(5)),
    providers::<sonarr_core::client::providers::Notification>().get
);
by_id!(
    notification_delete,
    "Notification",
    DELETE,
    "/api/v3/{kind}/{id}",
    "/api/v3/notification/5",
    (id(5)),
    providers::<sonarr_core::client::providers::Notification>().delete
);
by_id!(
    notification_update,
    "Notification",
    PUT,
    "/api/v3/{kind}/{id}",
    "/api/v3/notification/5",
    (
        serde_json::from_value::<models::NotificationResource>(serde_json::json!({"id": 5}))
            .unwrap(),
        models::ForceSave::No
    ),
    providers::<sonarr_core::client::providers::Notification>().update
);
by_id!(
    notification_test,
    "Notification",
    GET,
    "/api/v3/{kind}/{id}",
    "/api/v3/notification/5",
    (id(5), models::ForceTest::No),
    providers::<sonarr_core::client::providers::Notification>().test
);
by_id!(
    import_list_get,
    "Import list",
    GET,
    "/api/v3/{kind}/{id}",
    "/api/v3/importlist/5",
    (id(5)),
    providers::<sonarr_core::client::providers::ImportList>().get
);
by_id!(
    import_list_delete,
    "Import list",
    DELETE,
    "/api/v3/{kind}/{id}",
    "/api/v3/importlist/5",
    (id(5)),
    providers::<sonarr_core::client::providers::ImportList>().delete
);
by_id!(
    import_list_update,
    "Import list",
    PUT,
    "/api/v3/{kind}/{id}",
    "/api/v3/importlist/5",
    (
        serde_json::from_value::<models::ImportListResource>(serde_json::json!({"id": 5})).unwrap(),
        models::ForceSave::No
    ),
    providers::<sonarr_core::client::providers::ImportList>().update
);
by_id!(
    import_list_test,
    "Import list",
    GET,
    "/api/v3/{kind}/{id}",
    "/api/v3/importlist/5",
    (id(5), models::ForceTest::No),
    providers::<sonarr_core::client::providers::ImportList>().test
);
by_id!(
    exclusion_get,
    "Exclusion",
    GET,
    "/api/v3/importlistexclusion/{id}",
    "/api/v3/importlistexclusion/5",
    (id(5)),
    import_list_exclusions().get
);
by_id!(
    exclusion_delete,
    "Exclusion",
    DELETE,
    "/api/v3/importlistexclusion/{id}",
    "/api/v3/importlistexclusion/5",
    (id(5)),
    import_list_exclusions().delete
);
by_id!(
    exclusion_update,
    "Exclusion",
    PUT,
    "/api/v3/importlistexclusion/{id}",
    "/api/v3/importlistexclusion/5",
    (serde_json::from_value::<models::ImportListExclusionResource>(serde_json::json!({"id": 5}))
        .unwrap()),
    import_list_exclusions().update
);
by_id!(
    custom_format_get,
    "Custom format",
    GET,
    "/api/v3/customformat/{id}",
    "/api/v3/customformat/5",
    (id(5)),
    custom_formats().get
);
by_id!(
    custom_format_delete,
    "Custom format",
    DELETE,
    "/api/v3/customformat/{id}",
    "/api/v3/customformat/5",
    (id(5)),
    custom_formats().delete
);
by_id!(
    custom_format_update,
    "Custom format",
    PUT,
    "/api/v3/customformat/{id}",
    "/api/v3/customformat/5",
    (serde_json::from_value::<models::CustomFormatResource>(serde_json::json!({"id": 5})).unwrap()),
    custom_formats().update
);
by_id!(
    auto_tagging_get,
    "Auto tagging",
    GET,
    "/api/v3/autotagging/{id}",
    "/api/v3/autotagging/5",
    (id(5)),
    auto_tagging().get
);
by_id!(
    auto_tagging_delete,
    "Auto tagging",
    DELETE,
    "/api/v3/autotagging/{id}",
    "/api/v3/autotagging/5",
    (id(5)),
    auto_tagging().delete
);
by_id!(
    auto_tagging_update,
    "Auto tagging",
    PUT,
    "/api/v3/autotagging/{id}",
    "/api/v3/autotagging/5",
    (serde_json::from_value::<models::AutoTaggingResource>(serde_json::json!({"id": 5})).unwrap()),
    auto_tagging().update
);
by_id!(
    remote_path_mapping_get,
    "Remote path mapping",
    GET,
    "/api/v3/remotepathmapping/{id}",
    "/api/v3/remotepathmapping/5",
    (id(5)),
    remote_path_mappings().get
);
by_id!(
    remote_path_mapping_update,
    "Remote path mapping",
    PUT,
    "/api/v3/remotepathmapping/{id}",
    "/api/v3/remotepathmapping/5",
    (serde_json::from_value::<models::RemotePathMappingResource>(serde_json::json!({"id": 5}))
        .unwrap()),
    remote_path_mappings().update
);
by_id!(
    remote_path_mapping_delete,
    "Remote path mapping",
    DELETE,
    "/api/v3/remotepathmapping/{id}",
    "/api/v3/remotepathmapping/5",
    (id(5)),
    remote_path_mappings().delete
);
