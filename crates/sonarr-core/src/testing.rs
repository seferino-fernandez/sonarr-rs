//! Test support: an in-memory transport that records every request, and
//! builders for errors only the client produces.
//!
//! Nothing here is covered by semver: it changes with the client's tests.
//!
//! # Examples
//!
//! ```
//! use serde_json::json;
//! use sonarr_core::models::SeriesId;
//! use sonarr_core::testing::{InMemory, RecordedBody};
//! use sonarr_core::{Method, SonarrClient};
//!
//! # #[tokio::main(flavor = "current_thread")]
//! # async fn main() -> Result<(), sonarr_core::Error> {
//! let memory = InMemory::new();
//! memory.respond(
//!     Method::GET,
//!     "/api/v3/series/{id}",
//!     200,
//!     json!({"id": 7, "title": "Severance"}),
//! );
//! let client = SonarrClient::builder().in_memory(memory.clone()).build()?;
//!
//! let series = client.series().get(SeriesId::try_from(7)?).await?;
//! assert_eq!(series.title.as_deref(), Some("Severance"));
//!
//! let [request] = memory.requests().try_into().expect("one request");
//! assert_eq!(request.method, Method::GET);
//! assert_eq!(request.path, "/api/v3/series/7");
//! assert!(request.query.is_empty());
//! assert_eq!(request.body, RecordedBody::None);
//! # Ok(())
//! # }
//! ```

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use bytes::Bytes;
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue};
use reqwest::{Method, StatusCode};
use serde::Serialize;
use tokio::io::AsyncReadExt;
use url::Url;

use crate::request_spec::{Body, RequestSpec};
use crate::transport::Incoming;
use crate::{Error, Result};

/// The status an [`InMemory`] answers when no response is queued for a
/// request. No server sends it, so a test cannot mistake it for a real
/// answer.
pub const UNMATCHED_STATUS: u16 = 599;

/// A transport that answers from queued responses instead of a server and
/// records every request; build a client on it with
/// [`SonarrClientBuilder::in_memory`](crate::SonarrClientBuilder::in_memory).
///
/// Responses are queued per method and route template, the path as Sonarr
/// documents it with `{name}` placeholders, such as
/// `/api/v3/series/{id}`. A raw [`request`](crate::SonarrClient::request)
/// has the template `/{path}`. Queued responses answer in order and the
/// last one repeats. A request with none queued is answered with
/// [`UNMATCHED_STATUS`] and a message naming its method and template.
///
/// Clones share their queues, recordings and check, so keep one clone to
/// inspect what the client sent.
#[derive(Clone, Default)]
pub struct InMemory {
    state: Arc<Mutex<State>>,
    check: Option<Arc<Check>>,
}

type Check = dyn Fn(Queued<'_>) + Send + Sync;

impl std::fmt::Debug for InMemory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InMemory")
            .field("state", &self.state)
            .field("checked", &self.check.is_some())
            .finish()
    }
}

/// A response being queued, as an [`InMemory::checking`] check sees it.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Queued<'a> {
    /// The HTTP method it answers.
    pub method: &'a Method,
    /// The route template it answers, such as `/api/v3/series/{id}`.
    pub route: &'a str,
    /// The response status.
    pub status: u16,
    /// The response body.
    pub body: &'a [u8],
}

#[derive(Debug, Default)]
struct State {
    responses: HashMap<(Method, String), VecDeque<Canned>>,
    recorded: Vec<Recorded>,
}

/// One queued response: a status, headers and a body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Canned {
    status: u16,
    headers: Vec<(String, String)>,
    body: Bytes,
}

impl Canned {
    /// A `status` response with `body` as JSON. A body that cannot be
    /// serialized turns the response into an [`UNMATCHED_STATUS`] one that
    /// says so.
    pub fn json(status: u16, body: &impl Serialize) -> Self {
        match serde_json::to_vec(body) {
            Ok(bytes) => Self {
                status,
                headers: vec![(
                    CONTENT_TYPE.as_str().to_owned(),
                    "application/json".to_owned(),
                )],
                body: Bytes::from(bytes),
            },
            Err(error) => Self::text(
                UNMATCHED_STATUS,
                format!("InMemory cannot serialize the response body: {error}"),
            ),
        }
    }

    /// A `status` response with `body` as plain text.
    pub fn text(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            headers: vec![(CONTENT_TYPE.as_str().to_owned(), "text/plain".to_owned())],
            body: Bytes::from(body.into()),
        }
    }

    /// Adds the response header `name: value`. A name or value that is not
    /// valid in HTTP is dropped when the response is sent.
    #[must_use]
    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }
}

/// One request a client sent through an [`InMemory`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorded {
    /// The HTTP method.
    pub method: Method,
    /// The route template the request was answered by, such as
    /// `/api/v3/series/{id}`.
    pub route: &'static str,
    /// The percent-encoded path, such as `/api/v3/series/7`.
    pub path: String,
    /// The query pairs, unencoded and in the order they were sent.
    pub query: Vec<(String, String)>,
    /// The body.
    pub body: RecordedBody,
}

/// The body of a [`Recorded`] request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordedBody {
    /// No body.
    None,
    /// A JSON document.
    Json(serde_json::Value),
    /// One uploaded multipart file.
    Multipart {
        /// The form field.
        field: String,
        /// The file name sent with the part.
        file_name: String,
        /// The file's bytes.
        bytes: Vec<u8>,
    },
}

impl InMemory {
    /// An `InMemory` with nothing queued or recorded.
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues a `status` response with `body` as JSON for `method` requests
    /// to `route`, such as `/api/v3/series/{id}`.
    pub fn respond(&self, method: Method, route: &str, status: u16, body: impl Serialize) {
        self.respond_with(method, route, Canned::json(status, &body));
    }

    /// This `InMemory`, passing every response queued from now on to
    /// `check` first, such as to hold canned bodies to a published schema.
    /// The check panics to reject one.
    #[must_use]
    pub fn checking(self, check: impl Fn(Queued<'_>) + Send + Sync + 'static) -> Self {
        Self {
            check: Some(Arc::new(check)),
            ..self
        }
    }

    /// Queues `canned` for `method` requests to `route`.
    pub fn respond_with(&self, method: Method, route: &str, canned: Canned) {
        if let Some(check) = &self.check {
            check(Queued {
                method: &method,
                route,
                status: canned.status,
                body: &canned.body,
            });
        }
        self.lock()
            .responses
            .entry((method, route.to_owned()))
            .or_default()
            .push_back(canned);
    }

    /// Every request sent so far, oldest first.
    pub fn requests(&self) -> Vec<Recorded> {
        self.lock().recorded.clone()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // A test that panicked while holding the lock left whole values
        // behind, so the state is still worth reading.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records `spec`, sent to `url`, and answers it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Io`] when an upload cannot be read.
    pub(crate) async fn answer(&self, spec: RequestSpec, url: Url) -> Result<Incoming> {
        let route = spec.template();
        let body = match spec.body {
            Body::None => RecordedBody::None,
            Body::Json(bytes) => RecordedBody::Json(
                serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
            ),
            Body::Upload(mut upload) => {
                let mut bytes = Vec::new();
                upload
                    .reader
                    .read_to_end(&mut bytes)
                    .await
                    .map_err(Error::Io)?;
                RecordedBody::Multipart {
                    field: upload.field.to_owned(),
                    file_name: upload.file_name,
                    bytes,
                }
            }
        };
        let mut state = self.lock();
        state.recorded.push(Recorded {
            method: spec.method.clone(),
            route,
            path: url.path().to_owned(),
            query: spec.query,
            body,
        });
        let key = (spec.method, route.to_owned());
        let canned = match state.responses.get_mut(&key) {
            Some(queue) if queue.len() > 1 => queue.pop_front(),
            Some(queue) => queue.front().cloned(),
            None => None,
        };
        let canned = canned.unwrap_or_else(|| {
            Canned::text(
                UNMATCHED_STATUS,
                format!("InMemory has no response queued for {} {route}", key.0),
            )
        });
        Ok(incoming(canned, url))
    }
}

/// `canned` as a response from `url`.
fn incoming(canned: Canned, url: Url) -> Incoming {
    let Ok(status) = StatusCode::from_u16(canned.status) else {
        return incoming(
            Canned::text(
                UNMATCHED_STATUS,
                format!("InMemory cannot answer with status {}", canned.status),
            ),
            url,
        );
    };
    let headers: HeaderMap = canned
        .headers
        .iter()
        .filter_map(|(name, value)| {
            Some((
                HeaderName::try_from(name.as_str()).ok()?,
                HeaderValue::try_from(value.as_str()).ok()?,
            ))
        })
        .collect();
    Incoming::Buffered {
        status,
        headers,
        url,
        body: Some(canned.body),
    }
}

/// The error for a `status` answered with the body `message`:
/// [`Error::Authentication`] for 401, [`Error::Forbidden`] for 403, and
/// [`Error::Api`] for any other.
///
/// # Examples
///
/// ```
/// use sonarr_core::Error;
///
/// let Error::Api(api) = sonarr_core::testing::api_error(500, "boom") else {
///     unreachable!("api_error builds an Api error");
/// };
/// assert_eq!((api.status(), api.message()), (500, "boom"));
/// ```
pub fn api_error(status: u16, message: impl Into<String>) -> Error {
    Error::api(status, message.into())
}
