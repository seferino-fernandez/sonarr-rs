use serde_json::json;
use sonarr_catalog::ops::custom_formats::IncludeWhenRenaming;
use sonarr_catalog::ops::settings::Section;
use sonarr_catalog::ops::{
    auto_tagging, custom_formats, import_list_exclusions, quality_definitions,
    remote_path_mappings, settings,
};
use sonarr_core::client::settings::{
    DownloadClient, ImportList, Indexer, MediaManagement, Naming, NamingExamplesQuery,
};

use super::harness::{Row, delete, from_json, get, id, post, put, row};
use super::system::{PAGING, paging};

/// The two operations of the config section `S`, served at `route` with
/// the id `1`.
fn section<S: Section>(route: &'static str, update: &'static str) -> [Row; 2] {
    let config = json!({"id": 1, "enableCompletedDownloadHandling": true});
    [
        row::<settings::Get<S>>((), [get(route)]),
        row::<settings::Update<S>>(
            from_json(&config),
            [put(update).at(&format!("{route}/1")).json(config.clone())],
        ),
    ]
}

#[expect(clippy::too_many_lines, reason = "one row per operation")]
pub(crate) fn rows() -> Vec<Row> {
    let exclusion = json!({"id": 8, "tvdbId": 81189, "title": "Breaking Bad"});
    let custom_format = json!({"id": 12, "name": "x265", "includeCustomFormatWhenRenaming": false});
    let auto_tag = json!({"id": 14, "name": "Anime", "removeTagsAutomatically": true});
    let mapping = json!({"id": 15, "host": "nas", "remotePath": "/data/", "localPath": "/mnt/"});
    let definition = json!({"id": 1, "title": "HDTV-720p", "minSize": 2.5});
    let mut rows = vec![
        row::<import_list_exclusions::List>(
            paging(),
            [get("/api/v3/importlistexclusion/paged").query(&PAGING)],
        ),
        row::<import_list_exclusions::Get>(
            id(8),
            [get("/api/v3/importlistexclusion/{id}").at("/api/v3/importlistexclusion/8")],
        ),
        row::<import_list_exclusions::Create>(
            from_json(&exclusion),
            [post("/api/v3/importlistexclusion").json(exclusion.clone())],
        ),
        row::<import_list_exclusions::Update>(
            from_json(&exclusion),
            [put("/api/v3/importlistexclusion/{id}")
                .at("/api/v3/importlistexclusion/8")
                .json(exclusion)],
        ),
        row::<import_list_exclusions::Delete>(
            id(8),
            [delete("/api/v3/importlistexclusion/{id}").at("/api/v3/importlistexclusion/8")],
        ),
        row::<import_list_exclusions::BulkDelete>(
            vec![id(8), id(9)],
            [delete("/api/v3/importlistexclusion/bulk").json(json!({"ids": [8, 9]}))],
        ),
        row::<custom_formats::List>((), [get("/api/v3/customformat").list()]),
        row::<custom_formats::Get>(
            id(12),
            [get("/api/v3/customformat/{id}").at("/api/v3/customformat/12")],
        ),
        row::<custom_formats::Schema>((), [get("/api/v3/customformat/schema")]),
        row::<custom_formats::Create>(
            from_json(&custom_format),
            [post("/api/v3/customformat").json(custom_format.clone())],
        ),
        row::<custom_formats::Update>(
            from_json(&custom_format),
            [put("/api/v3/customformat/{id}")
                .at("/api/v3/customformat/12")
                .json(custom_format)],
        ),
        row::<custom_formats::Delete>(
            id(12),
            [delete("/api/v3/customformat/{id}").at("/api/v3/customformat/12")],
        ),
        row::<custom_formats::BulkEdit>(
            IncludeWhenRenaming {
                ids: vec![id(12), id(13)],
                include: true,
            },
            [put("/api/v3/customformat/bulk")
                .json(json!({"ids": [12, 13], "includeCustomFormatWhenRenaming": true}))
                .list()],
        ),
        row::<custom_formats::BulkDelete>(
            vec![id(12), id(13)],
            [delete("/api/v3/customformat/bulk").json(json!({"ids": [12, 13]}))],
        ),
        row::<auto_tagging::List>((), [get("/api/v3/autotagging").list()]),
        row::<auto_tagging::Get>(
            id(14),
            [get("/api/v3/autotagging/{id}").at("/api/v3/autotagging/14")],
        ),
        row::<auto_tagging::Schema>((), [get("/api/v3/autotagging/schema").list()]),
        row::<auto_tagging::Create>(
            from_json(&auto_tag),
            [post("/api/v3/autotagging").json(auto_tag.clone())],
        ),
        row::<auto_tagging::Update>(
            from_json(&auto_tag),
            [put("/api/v3/autotagging/{id}")
                .at("/api/v3/autotagging/14")
                .json(auto_tag)],
        ),
        row::<auto_tagging::Delete>(
            id(14),
            [delete("/api/v3/autotagging/{id}").at("/api/v3/autotagging/14")],
        ),
        row::<remote_path_mappings::List>((), [get("/api/v3/remotepathmapping").list()]),
        row::<remote_path_mappings::Get>(
            id(15),
            [get("/api/v3/remotepathmapping/{id}").at("/api/v3/remotepathmapping/15")],
        ),
        row::<remote_path_mappings::Create>(
            from_json(&mapping),
            [post("/api/v3/remotepathmapping").json(mapping.clone())],
        ),
        row::<remote_path_mappings::Update>(
            from_json(&mapping),
            [put("/api/v3/remotepathmapping/{id}")
                .at("/api/v3/remotepathmapping/15")
                .json(mapping)],
        ),
        row::<remote_path_mappings::Delete>(
            id(15),
            [delete("/api/v3/remotepathmapping/{id}").at("/api/v3/remotepathmapping/15")],
        ),
        row::<settings::AnySection<settings::any::Get>>(
            settings::Sectioned::ImportList(()),
            [get("/api/v3/config/importlist")],
        ),
        row::<settings::AnySection<settings::any::Update>>(
            settings::Sectioned::Naming(from_json(&json!({"id": 1, "renameEpisodes": true}))),
            [put("/api/v3/config/naming/{id}")
                .at("/api/v3/config/naming/1")
                .json(json!({"id": 1, "renameEpisodes": true}))],
        ),
        row::<settings::NamingExamples>(
            NamingExamplesQuery {
                rename_episodes: Some(true),
                replace_illegal_characters: Some(false),
                colon_replacement_format: Some(4),
                custom_colon_replacement_format: Some(" -".to_owned()),
                multi_episode_style: Some(5),
                standard_episode_format: Some("{Series Title} - S{season:00}".to_owned()),
                daily_episode_format: Some("{Air-Date}".to_owned()),
                anime_episode_format: Some("{absolute:000}".to_owned()),
                series_folder_format: Some("{Series Title}".to_owned()),
                season_folder_format: Some("Season {season}".to_owned()),
                specials_folder_format: Some("Specials".to_owned()),
                id: Some(1),
                resource_name: Some("naming".to_owned()),
            },
            [get("/api/v3/config/naming/examples").query(&[
                ("renameEpisodes", "true"),
                ("replaceIllegalCharacters", "false"),
                ("colonReplacementFormat", "4"),
                ("customColonReplacementFormat", " -"),
                ("multiEpisodeStyle", "5"),
                ("standardEpisodeFormat", "{Series Title} - S{season:00}"),
                ("dailyEpisodeFormat", "{Air-Date}"),
                ("animeEpisodeFormat", "{absolute:000}"),
                ("seriesFolderFormat", "{Series Title}"),
                ("seasonFolderFormat", "Season {season}"),
                ("specialsFolderFormat", "Specials"),
                ("id", "1"),
                ("resourceName", "naming"),
            ])],
        ),
        row::<quality_definitions::List>((), [get("/api/v3/qualitydefinition").list()]),
        row::<quality_definitions::Get>(
            id(1),
            [get("/api/v3/qualitydefinition/{id}").at("/api/v3/qualitydefinition/1")],
        ),
        row::<quality_definitions::Update>(
            from_json(&definition),
            [put("/api/v3/qualitydefinition/{id}")
                .at("/api/v3/qualitydefinition/1")
                .json(definition.clone())],
        ),
        row::<quality_definitions::BulkUpdate>(
            vec![from_json(&definition)],
            [put("/api/v3/qualitydefinition/update")
                .json(json!([definition]))
                .list()],
        ),
        row::<quality_definitions::Limits>((), [get("/api/v3/qualitydefinition/limits")]),
    ];
    rows.extend(section::<Naming>(
        "/api/v3/config/naming",
        "/api/v3/config/naming/{id}",
    ));
    rows.extend(section::<MediaManagement>(
        "/api/v3/config/mediamanagement",
        "/api/v3/config/mediamanagement/{id}",
    ));
    rows.extend(section::<Indexer>(
        "/api/v3/config/indexer",
        "/api/v3/config/indexer/{id}",
    ));
    rows.extend(section::<DownloadClient>(
        "/api/v3/config/downloadclient",
        "/api/v3/config/downloadclient/{id}",
    ));
    rows.extend(section::<ImportList>(
        "/api/v3/config/importlist",
        "/api/v3/config/importlist/{id}",
    ));
    rows
}
