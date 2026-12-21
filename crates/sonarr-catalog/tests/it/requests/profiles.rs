use serde_json::json;
use sonarr_catalog::ops::delay_profiles::ReorderParams;
use sonarr_catalog::ops::{
    delay_profiles, language_profiles, quality_profiles, release_profiles, root_folders, tags,
};

use super::harness::{Row, delete, from_json, get, id, post, put, row};

#[expect(clippy::too_many_lines, reason = "one row per operation")]
pub(crate) fn rows() -> Vec<Row> {
    let quality_profile = json!({"id": 4, "name": "HD-1080p", "upgradeAllowed": true});
    let root_folder = json!({"path": "/tv"});
    let tag = json!({"id": 3, "label": "anime"});
    let delay_profile = json!({"id": 2, "enableUsenet": true, "usenetDelay": 60, "tags": [3]});
    let release_profile = json!({"id": 6, "name": "No x265", "ignored": ["x265"]});
    vec![
        row::<quality_profiles::List>((), [get("/api/v3/qualityprofile").list()]),
        row::<quality_profiles::Get>(
            id(4),
            [get("/api/v3/qualityprofile/{id}").at("/api/v3/qualityprofile/4")],
        ),
        row::<quality_profiles::Create>(
            from_json(&quality_profile),
            [post("/api/v3/qualityprofile").json(quality_profile.clone())],
        ),
        row::<quality_profiles::Update>(
            from_json(&quality_profile),
            [put("/api/v3/qualityprofile/{id}")
                .at("/api/v3/qualityprofile/4")
                .json(quality_profile)],
        ),
        row::<quality_profiles::Delete>(
            id(4),
            [delete("/api/v3/qualityprofile/{id}").at("/api/v3/qualityprofile/4")],
        ),
        row::<quality_profiles::Schema>((), [get("/api/v3/qualityprofile/schema")]),
        row::<language_profiles::List>((), [get("/api/v3/languageprofile").list()]),
        row::<language_profiles::Get>(
            id(1),
            [get("/api/v3/languageprofile/{id}").at("/api/v3/languageprofile/1")],
        ),
        row::<root_folders::List>((), [get("/api/v3/rootfolder").list()]),
        row::<root_folders::Get>(
            id(9),
            [get("/api/v3/rootfolder/{id}").at("/api/v3/rootfolder/9")],
        ),
        row::<root_folders::Create>(
            from_json(&root_folder),
            [post("/api/v3/rootfolder").json(root_folder)],
        ),
        row::<root_folders::Delete>(
            id(9),
            [delete("/api/v3/rootfolder/{id}").at("/api/v3/rootfolder/9")],
        ),
        row::<tags::List>((), [get("/api/v3/tag").list()]),
        row::<tags::Get>(id(3), [get("/api/v3/tag/{id}").at("/api/v3/tag/3")]),
        row::<tags::Create>(
            from_json(&json!({"label": "anime"})),
            [post("/api/v3/tag").json(json!({"label": "anime"}))],
        ),
        row::<tags::Delete>(id(3), [delete("/api/v3/tag/{id}").at("/api/v3/tag/3")]),
        row::<tags::Details>((), [get("/api/v3/tag/detail").list()]),
        row::<tags::Detail>(
            id(3),
            [get("/api/v3/tag/detail/{id}").at("/api/v3/tag/detail/3")],
        ),
        row::<tags::Update>(
            from_json(&tag),
            [put("/api/v3/tag/{id}").at("/api/v3/tag/3").json(tag)],
        ),
        row::<delay_profiles::List>((), [get("/api/v3/delayprofile").list()]),
        row::<delay_profiles::Get>(
            id(2),
            [get("/api/v3/delayprofile/{id}").at("/api/v3/delayprofile/2")],
        ),
        row::<delay_profiles::Create>(
            from_json(&delay_profile),
            [post("/api/v3/delayprofile").json(delay_profile.clone())],
        ),
        row::<delay_profiles::Update>(
            from_json(&delay_profile),
            [put("/api/v3/delayprofile/{id}")
                .at("/api/v3/delayprofile/2")
                .json(delay_profile)],
        ),
        row::<delay_profiles::Delete>(
            id(2),
            [delete("/api/v3/delayprofile/{id}").at("/api/v3/delayprofile/2")],
        ),
        row::<delay_profiles::Reorder>(
            ReorderParams {
                id: id(2),
                after: Some(id(5)),
            },
            [put("/api/v3/delayprofile/reorder/{id}")
                .at("/api/v3/delayprofile/reorder/2")
                .query(&[("after", "5")])
                .list()],
        ),
        row::<release_profiles::List>((), [get("/api/v3/releaseprofile").list()]),
        row::<release_profiles::Get>(
            id(6),
            [get("/api/v3/releaseprofile/{id}").at("/api/v3/releaseprofile/6")],
        ),
        row::<release_profiles::Create>(
            from_json(&release_profile),
            [post("/api/v3/releaseprofile").json(release_profile.clone())],
        ),
        row::<release_profiles::Update>(
            from_json(&release_profile),
            [put("/api/v3/releaseprofile/{id}")
                .at("/api/v3/releaseprofile/6")
                .json(release_profile)],
        ),
        row::<release_profiles::Delete>(
            id(6),
            [delete("/api/v3/releaseprofile/{id}").at("/api/v3/releaseprofile/6")],
        ),
    ]
}
