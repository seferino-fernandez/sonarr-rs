//! Each hand-written MCP face: its arguments become the requests it sends,
//! and the output becomes the result it returns.

use serde_json::{Value, json};
use sonarr_catalog::mcp::McpOperation;
use sonarr_core::Method;
use sonarr_core::testing::{Canned, InMemory, RecordedBody};

use crate::common::client_for;
use crate::common::memory;

mod activity;
mod library;
mod profiles;
mod providers;
mod system;

/// One request a tool sends: `METHOD path?query`, then its JSON body.
pub(crate) fn sent(memory: &InMemory) -> Vec<String> {
    memory
        .requests()
        .into_iter()
        .map(|request| {
            let query = request
                .query
                .iter()
                .map(|(name, value)| format!("{name}={value}"))
                .collect::<Vec<_>>()
                .join("&");
            let mut line = format!("{} {}", request.method, request.path);
            if !query.is_empty() {
                line.push('?');
                line.push_str(&query);
            }
            if let RecordedBody::Json(body) = request.body {
                line.push(' ');
                line.push_str(&body.to_string());
            }
            line
        })
        .collect()
}

/// Decodes `args` for `O`, checks them, runs `O` against `memory` and
/// returns the serialized tool result, or the refusal or error text.
pub(crate) async fn run<O: McpOperation>(memory: &InMemory, args: Value) -> Result<Value, String> {
    let args: O::Args = serde_json::from_value(args).map_err(|error| error.to_string())?;
    let (params, shape) = O::params(args).map_err(|invalid| invalid.0)?;
    let output = O::call(&client_for(memory), params)
        .await
        .map_err(|error| error.to_string())?;
    serde_json::to_value(O::result(output, shape)).map_err(|error| error.to_string())
}

/// An in-memory Sonarr answering each `(method, route, body)`.
pub(crate) fn sonarr(replies: &[(Method, &str, Value)]) -> InMemory {
    let memory = memory();
    for (method, route, body) in replies {
        if *route == "/api" {
            let canned = Canned::json(200, body).header("X-Application-Version", "5.0.0.1");
            memory.respond_with(method.clone(), route, canned);
        } else {
            memory.respond(method.clone(), route, 200, body);
        }
    }
    memory
}

/// An in-memory Sonarr answering `route` with `text`.
pub(crate) fn text(method: Method, route: &str, body: &str) -> InMemory {
    let memory = memory();
    memory.respond_with(method, route, Canned::text(200, body));
    memory
}

/// Runs `O` with `args` against `replies`, and checks the requests it sent
/// and the result it returned.
pub(crate) async fn check<O: McpOperation>(
    args: Value,
    replies: &[(Method, &str, Value)],
    requests: &[&str],
    result: Value,
) {
    let memory = sonarr(replies);
    let returned = run::<O>(&memory, args).await;
    assert_eq!(sent(&memory), requests, "{}", std::any::type_name::<O>());
    assert_eq!(returned, Ok(result), "{}", std::any::type_name::<O>());
}

/// Checks that `O` refuses `args` with `refusal` before any request.
pub(crate) async fn refuses<O: McpOperation>(args: Value, refusal: &str) {
    let memory = memory();
    let returned = run::<O>(&memory, args).await;
    assert_eq!(
        returned,
        Err(refusal.to_owned()),
        "{}",
        std::any::type_name::<O>()
    );
    assert_eq!(sent(&memory), Vec::<String>::new());
}

/// A paged response holding `records`.
pub(crate) fn page(records: &Value) -> Value {
    json!({"page": 2, "pageSize": 10, "totalRecords": 11, "records": records})
}
