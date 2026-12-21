use serde_json::json;
use sonarr_catalog::ops::{
    custom_formats, delay_profiles, import_list_exclusions, quality_definitions,
    remote_path_mappings, root_folders, tags,
};
use sonarr_core::Method;

use super::{check, page, refuses};

#[tokio::test]
async fn small_writes_build_their_resource_from_the_arguments() {
    check::<root_folders::Create>(
        json!({"path": "/tv"}),
        &[(
            Method::POST,
            "/api/v3/rootfolder",
            json!({"id": 2, "path": "/tv"}),
        )],
        &[r#"POST /api/v3/rootfolder {"path":"/tv"}"#],
        json!({"id": 2, "path": "/tv"}),
    )
    .await;
    check::<tags::Create>(
        json!({"label": "anime"}),
        &[(
            Method::POST,
            "/api/v3/tag",
            json!({"id": 3, "label": "anime"}),
        )],
        &[r#"POST /api/v3/tag {"label":"anime"}"#],
        json!({"id": 3, "label": "anime"}),
    )
    .await;
    check::<tags::Update>(
        json!({"id": 3, "label": "cartoons"}),
        &[(
            Method::PUT,
            "/api/v3/tag/{id}",
            json!({"id": 3, "label": "cartoons"}),
        )],
        &[r#"PUT /api/v3/tag/3 {"id":3,"label":"cartoons"}"#],
        json!({"id": 3, "label": "cartoons"}),
    )
    .await;
    let mapping = json!({"host": "nas", "remotePath": "/data/", "localPath": "/mnt/"});
    check::<remote_path_mappings::Create>(
        json!({"host": "nas", "remote_path": "/data/", "local_path": "/mnt/"}),
        &[(Method::POST, "/api/v3/remotepathmapping", mapping.clone())],
        &[r#"POST /api/v3/remotepathmapping {"host":"nas","localPath":"/mnt/","remotePath":"/data/"}"#],
        mapping.clone(),
    )
    .await;
    check::<remote_path_mappings::Update>(
        json!({"id": 15, "host": "nas", "remote_path": "/data/", "local_path": "/mnt/"}),
        &[(Method::PUT, "/api/v3/remotepathmapping/{id}", mapping.clone())],
        &[r#"PUT /api/v3/remotepathmapping/15 {"host":"nas","id":15,"localPath":"/mnt/","remotePath":"/data/"}"#],
        mapping,
    )
    .await;
}

#[tokio::test]
async fn custom_format_tools_send_their_edits() {
    check::<custom_formats::Schema>(
        json!({}),
        &[(
            Method::GET,
            "/api/v3/customformat/schema",
            json!([{"implementation": "ReleaseTitleSpecification"}]),
        )],
        &["GET /api/v3/customformat/schema"],
        json!({"items": [{"implementation": "ReleaseTitleSpecification"}], "count": 1}),
    )
    .await;
    check::<custom_formats::Schema>(
        json!({}),
        &[(
            Method::GET,
            "/api/v3/customformat/schema",
            json!({"unexpected": true}),
        )],
        &["GET /api/v3/customformat/schema"],
        json!({"items": [{"unexpected": true}], "count": 1}),
    )
    .await;
    check::<custom_formats::BulkEdit>(
        json!({"ids": [12], "include_custom_format_when_renaming": true}),
        &[(
            Method::PUT,
            "/api/v3/customformat/bulk",
            json!([{"id": 12, "name": "x265", "specifications": []}]),
        )],
        &[r#"PUT /api/v3/customformat/bulk {"ids":[12],"includeCustomFormatWhenRenaming":true}"#],
        json!({"items": [{"id": 12, "name": "x265"}], "count": 1}),
    )
    .await;
    refuses::<custom_formats::BulkEdit>(
        json!({"ids": [], "include_custom_format_when_renaming": true}),
        "ids must contain at least one id",
    )
    .await;
}

#[tokio::test]
async fn exclusions_page_on_the_server() {
    check::<import_list_exclusions::List>(
        json!({"page": 2, "page_size": 10, "sort_key": "title", "sort_direction": "ascending"}),
        &[(Method::GET, "/api/v3/importlistexclusion/paged", page(&json!([{"id": 8, "tvdbId": 81189, "title": "x"}])))],
        &["GET /api/v3/importlistexclusion/paged?page=2&pageSize=10&sortKey=title&sortDirection=ascending"],
        json!({"items": [{"id": 8, "tvdbId": 81189, "title": "x"}], "count": 1, "page": 2, "page_size": 10, "total_records": 11}),
    )
    .await;
}

#[tokio::test]
async fn delay_profiles_reorder_and_definitions_update_in_bulk() {
    check::<delay_profiles::Reorder>(
        json!({"id": 3, "after": 2}),
        &[(
            Method::PUT,
            "/api/v3/delayprofile/reorder/{id}",
            json!([{"id": 2, "order": 1, "tags": []}]),
        )],
        &["PUT /api/v3/delayprofile/reorder/3?after=2"],
        json!({"items": [{"id": 2, "order": 1, "tags": []}], "count": 1}),
    )
    .await;
    check::<quality_definitions::BulkUpdate>(
        json!({"resource": [{"id": 1, "title": "SDTV", "quality": {}}]}),
        &[(
            Method::PUT,
            "/api/v3/qualitydefinition/update",
            json!([{"id": 1, "title": "SDTV", "quality": {}}]),
        )],
        &[r#"PUT /api/v3/qualitydefinition/update [{"id":1,"quality":{},"title":"SDTV"}]"#],
        json!({"items": [{"id": 1, "title": "SDTV"}], "count": 1}),
    )
    .await;
}
