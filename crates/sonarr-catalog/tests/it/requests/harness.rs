use std::any::type_name;
use std::future::Future;
use std::pin::Pin;

use serde_json::{Value, json};
use sonarr_catalog::Operation;
use sonarr_core::testing::{Canned, Recorded, RecordedBody};
use sonarr_core::{Method, SonarrClient};

use crate::common::client_for;
use crate::common::memory;

type Outcome = Pin<Box<dyn Future<Output = Result<(), String>> + Send>>;

/// One operation's sample call and the requests it must send, in order.
pub(crate) struct Row {
    pub(crate) operation: &'static str,
    call: Box<dyn FnOnce(SonarrClient) -> Outcome + Send>,
    expected: Vec<Expect>,
}

impl Row {
    /// The method and expanded route of every request the row expects.
    pub(crate) fn routes(&self) -> impl Iterator<Item = (String, String)> + '_ {
        self.expected.iter().map(Expect::documented_route)
    }
}

/// Runs `O` with `params` and expects exactly `expected`.
pub(crate) fn row<O>(params: O::Params, expected: impl Into<Vec<Expect>>) -> Row
where
    O: Operation,
    O::Params: 'static,
{
    Row {
        operation: type_name::<O>(),
        call: Box::new(move |client| {
            Box::pin(async move {
                O::call(&client, params)
                    .await
                    .map(drop)
                    .map_err(|error| format!("{error:?}"))
            })
        }),
        expected: expected.into(),
    }
}

/// Runs `O` once with each sample's parameters, in order, and expects the
/// requests of every sample: for an operation whose parameters choose
/// between routes.
pub(crate) fn row_each<O, const N: usize>(samples: [(O::Params, Vec<Expect>); N]) -> Row
where
    O: Operation,
    O::Params: 'static,
{
    let (params, expected): (Vec<O::Params>, Vec<Vec<Expect>>) = samples.into_iter().unzip();
    Row {
        operation: type_name::<O>(),
        call: Box::new(move |client| {
            Box::pin(async move {
                for sample in params {
                    O::call(&client, sample)
                        .await
                        .map_err(|error| format!("{error:?}"))?;
                }
                Ok(())
            })
        }),
        expected: expected.into_iter().flatten().collect(),
    }
}

/// One expected request and the canned answer it gets.
pub(crate) struct Expect {
    method: Method,
    route: &'static str,
    path: String,
    query: Vec<(String, String)>,
    body: RecordedBody,
    reply: Canned,
}

impl Expect {
    /// A `method` request to `route`, a path without placeholders, with no
    /// query or body, answered with `200 {}`.
    pub(crate) fn new(method: Method, route: &'static str) -> Self {
        Self {
            method,
            route,
            path: route.to_owned(),
            query: Vec::new(),
            body: RecordedBody::None,
            reply: Canned::json(200, &json!({})),
        }
    }

    /// The expanded path of a route with placeholders.
    pub(crate) fn at(mut self, path: &str) -> Self {
        path.clone_into(&mut self.path);
        self
    }

    /// The exact query pairs, in order.
    pub(crate) fn query(mut self, pairs: &[(&str, &str)]) -> Self {
        self.query = pairs
            .iter()
            .map(|&(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        self
    }

    /// The exact JSON body.
    pub(crate) fn json(mut self, body: Value) -> Self {
        self.body = RecordedBody::Json(body);
        self
    }

    /// Answers with `200` and `body`.
    pub(crate) fn reply(self, body: impl serde::Serialize) -> Self {
        self.reply_with(Canned::json(200, &body))
    }

    /// Answers with `canned`.
    pub(crate) fn reply_with(mut self, canned: Canned) -> Self {
        self.reply = canned;
        self
    }

    /// Answers with an empty list.
    pub(crate) fn list(self) -> Self {
        self.reply(json!([]))
    }

    /// Answers with no body.
    pub(crate) fn empty(self) -> Self {
        self.reply_with(Canned::text(200, ""))
    }

    /// The method and route, with a `{kind}` placeholder filled in from the
    /// path: the client serves every provider kind through one route, where
    /// the documents list each kind's routes apart.
    fn documented_route(&self) -> (String, String) {
        let route: Vec<&str> = self
            .route
            .split('/')
            .zip(self.path.split('/'))
            .map(|(template, path)| if template == "{kind}" { path } else { template })
            .collect();
        (self.method.to_string(), route.join("/"))
    }

    fn recorded(&self) -> Recorded {
        Recorded {
            method: self.method.clone(),
            route: self.route,
            path: self.path.clone(),
            query: self.query.clone(),
            body: self.body.clone(),
        }
    }
}

pub(crate) fn get(route: &'static str) -> Expect {
    Expect::new(Method::GET, route)
}

pub(crate) fn post(route: &'static str) -> Expect {
    Expect::new(Method::POST, route)
}

pub(crate) fn put(route: &'static str) -> Expect {
    Expect::new(Method::PUT, route)
}

pub(crate) fn delete(route: &'static str) -> Expect {
    Expect::new(Method::DELETE, route).empty()
}

/// The id `value` as an id type.
#[expect(clippy::expect_used, reason = "sample ids are positive literals")]
pub(crate) fn id<T>(value: i32) -> T
where
    T: TryFrom<i32>,
    T::Error: std::fmt::Debug,
{
    T::try_from(value).expect("a positive id")
}

/// `value` decoded as a model, for a sample resource whose JSON is also the
/// expected body.
#[expect(clippy::expect_used, reason = "sample resources are valid literals")]
pub(crate) fn from_json<T: serde::de::DeserializeOwned>(value: &Value) -> T {
    serde_json::from_value(value.clone()).expect("a valid sample resource")
}

/// The server detection a Sonarr v5 operation sends first.
#[cfg(feature = "v5")]
pub(crate) fn detect_v5() -> Expect {
    get("/api").reply_with(
        Canned::json(200, &crate::common::fixture("v3", "api_info_v5_current"))
            .header("X-Application-Version", "5.0.0.1"),
    )
}

/// Runs `row` and describes how its requests or outcome differ from the
/// row, or `None` when they match.
pub(crate) async fn mismatch(row: Row) -> Option<String> {
    let memory = memory();
    for expect in &row.expected {
        memory.respond_with(expect.method.clone(), expect.route, expect.reply.clone());
    }
    let outcome = (row.call)(client_for(&memory)).await;
    let sent = memory.requests();
    let wanted: Vec<Recorded> = row.expected.iter().map(Expect::recorded).collect();
    if sent == wanted && outcome.is_ok() {
        return None;
    }
    Some(format!(
        "{}\n  outcome: {outcome:?}\n  sent:   {sent:#?}\n  wanted: {wanted:#?}",
        row.operation
    ))
}
