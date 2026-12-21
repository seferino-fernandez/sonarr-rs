use serde_json::json;
use sonarr_catalog::Operation;
use sonarr_catalog::ops::series::{Add, AddLookup, AddParams};
use sonarr_core::models::QualityProfileId;
use sonarr_core::testing::InMemory;
use sonarr_core::{Error, Method};

use crate::common::client_for;
use crate::common::memory;

fn params(lookup: AddLookup, quality_profile_id: QualityProfileId) -> AddParams {
    AddParams {
        lookup,
        quality_profile_id,
        root_folder: "/tv".to_owned(),
        language_profile_id: None,
        monitored: false,
    }
}

fn lookup_answering(results: serde_json::Value) -> InMemory {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/series/lookup", 200, results);
    memory.respond(Method::POST, "/api/v3/series", 201, json!({"id": 9}));
    memory
}

#[tokio::test]
async fn a_free_text_add_takes_the_first_match() {
    let memory = lookup_answering(json!([{"title": "First", "tvdbId": 1}, {"title": "Second"}]));
    let lookup = AddLookup::FirstMatch("show".to_owned());
    Add::call(&client_for(&memory), params(lookup, 4.try_into().unwrap()))
        .await
        .unwrap();
    let requests = memory.requests();
    assert_eq!(requests.len(), 2);
    let sonarr_core::testing::RecordedBody::Json(body) = &requests[1].body else {
        panic!("the add posts JSON");
    };
    assert_eq!(body["title"], "First");
}

#[tokio::test]
async fn an_add_without_a_match_sends_no_post() {
    for (lookup, results, kind) in [
        (
            AddLookup::FirstMatch("show".to_owned()),
            json!([]),
            "Series matching",
        ),
        (
            AddLookup::Tvdb(81189.try_into().unwrap()),
            json!([{"title": "Other", "tvdbId": 81190}, {"title": "No id"}]),
            "Series with TVDB id",
        ),
    ] {
        let memory = lookup_answering(results);
        let error = Add::call(&client_for(&memory), params(lookup, 4.try_into().unwrap()))
            .await
            .unwrap_err();
        assert!(
            matches!(error, Error::NotFound { kind: found, .. } if found == kind),
            "{error:?}"
        );
        assert_eq!(memory.requests().len(), 1);
    }
}
