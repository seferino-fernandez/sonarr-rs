//! Offline tests for the language and indexer-flag reference lists.

use sonarr_core::Method;
use sonarr_core::testing::{InMemory, RecordedBody};

use crate::common::{client_for, fixture, memory, only_request};

fn assert_sent(memory: &InMemory, path: &str) {
    let request = only_request(memory);
    assert_eq!(
        (request.method, request.path.as_str(), request.query.len()),
        (Method::GET, path, 0)
    );
    assert_eq!(request.body, RecordedBody::None);
}

#[tokio::test]
async fn languages_sends_get_and_parses() {
    let memory = memory();
    let mut body = fixture("v3", "languages");
    body[1]["futureField"] = 7.into();
    memory.respond(Method::GET, "/api/v3/language", 200, body);

    let languages = client_for(&memory).languages().list().await.unwrap();
    assert_sent(&memory, "/api/v3/language");
    assert_eq!(languages.len(), 2);
    assert_eq!(languages[0].id, Some(0));
    assert_eq!(languages[0].name, Some("Unknown".to_owned()));
    assert_eq!(languages[1].id, Some(1));
    assert_eq!(languages[1].name, Some("English".to_owned()));
    assert_eq!(
        languages[1].extra.get("futureField"),
        Some(&serde_json::json!(7))
    );
}

#[tokio::test]
async fn indexer_flags_sends_get_and_parses() {
    let memory = memory();
    let mut body = fixture("v3", "indexer_flags");
    body[1]["futureField"] = 7.into();
    memory.respond(Method::GET, "/api/v3/indexerflag", 200, body);

    let flags = client_for(&memory).indexer_flags().list().await.unwrap();
    assert_sent(&memory, "/api/v3/indexerflag");
    assert_eq!(flags.len(), 2);
    assert_eq!(flags[0].id, Some(1));
    assert_eq!(flags[0].name, Some("G_Freeleech".to_owned()));
    assert_eq!(flags[1].id, Some(2));
    assert_eq!(flags[1].name, Some("G_Halfleech".to_owned()));
    assert_eq!(
        flags[1].extra.get("futureField"),
        Some(&serde_json::json!(7))
    );
}
