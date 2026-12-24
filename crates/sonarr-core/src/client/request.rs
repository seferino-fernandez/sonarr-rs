//! Raw requests to endpoints without a typed method.

use bytes::Bytes;
use reqwest::Method;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::io::AsyncWrite;

use super::SonarrClient;
use crate::request_spec::RequestSpec;
use crate::transport::ApiBase;
use crate::{Error, Result};

impl SonarrClient {
    /// A raw `method` request to the path made of `segments`, for an
    /// endpoint without a typed method.
    ///
    /// The segments start at the base URL, so the API version is one of
    /// them: `["api", "v3", "system", "task"]` or `["api", "v5", ...]`. Each
    /// segment is percent-encoded, so pass it unencoded. The request carries
    /// the client's authentication and its errors are mapped as described
    /// under [errors](crate#errors).
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use sonarr_core::{Method, SonarrClient};
    ///
    /// # async fn run(client: SonarrClient) -> Result<(), sonarr_core::Error> {
    /// let tasks: Vec<sonarr_core::models::TaskResource> = client
    ///     .request(Method::GET, ["api", "v3", "system", "task"])
    ///     .send()
    ///     .await?;
    /// client
    ///     .request(Method::DELETE, ["api", "v5", "blocklist", "7"])
    ///     .send::<()>()
    ///     .await?;
    /// let cover = client
    ///     .request(Method::GET, ["api", "v3", "mediacover", "12", "poster.jpg"])
    ///     .send_bytes()
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn request<I, S>(&self, method: Method, segments: I) -> Request<'_>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Request {
            client: self,
            method,
            segments: segments.into_iter().map(Into::into).collect(),
            query: Vec::new(),
            body: None,
        }
    }
}

/// A raw request built by [`SonarrClient::request`].
///
/// Add query pairs and a JSON body, then await one of the send methods. Its
/// `Debug` shows the method and path only, because the query and body can carry
/// credentials.
#[must_use = "a request sends nothing until a send method is awaited"]
pub struct Request<'a> {
    client: &'a SonarrClient,
    method: Method,
    segments: Vec<String>,
    query: Vec<(String, String)>,
    body: Option<serde_json::Result<serde_json::Value>>,
}

impl std::fmt::Debug for Request<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Request")
            .field("method", &self.method)
            .field("segments", &self.segments)
            .finish_non_exhaustive()
    }
}

impl Request<'_> {
    /// Appends `pairs` to the query string, in order; a key may repeat.
    pub fn query<K, V>(mut self, pairs: &[(K, V)]) -> Self
    where
        K: AsRef<str>,
        V: AsRef<str>,
    {
        self.query.extend(
            pairs
                .iter()
                .map(|(key, value)| (key.as_ref().to_owned(), value.as_ref().to_owned())),
        );
        self
    }

    /// Sends `body` as JSON, replacing any body set before.
    pub fn json<B: Serialize + ?Sized>(mut self, body: &B) -> Self {
        self.body = Some(serde_json::to_value(body));
        self
    }

    /// Sends the request and decodes the response body as `T`.
    ///
    /// An empty success body decodes as JSON `null`, so `T = ()` suits an
    /// endpoint that answers without a body and `Option<_>` one that may.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::InvalidInput`] for the
    /// field `body`, without sending anything, when the body cannot be
    /// serialized as JSON.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not stop Sonarr
    /// from acting on it.
    pub async fn send<T: DeserializeOwned>(self) -> Result<T> {
        let client = self.client;
        let spec = self.into_spec()?;
        let route = spec.route;
        client.transport().send(spec).await?.json(route).await
    }

    /// Sends the request and returns the response body as bytes, for an
    /// endpoint whose success body is not JSON, such as a media cover.
    ///
    /// The body is read under the transfer timeout rather than the request
    /// timeout. An empty success body is empty.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors), apart from [`Error::Deserialization`],
    /// which this never returns.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not stop Sonarr
    /// from acting on it.
    pub async fn send_bytes(self) -> Result<Bytes> {
        let mut buffer = Vec::new();
        self.write_to(&mut buffer).await?;
        Ok(Bytes::from(buffer))
    }

    /// Sends the request and streams the response body into `writer`,
    /// returning the number of bytes written. The body is read under the
    /// transfer timeout and never held in memory whole.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors), apart from [`Error::Deserialization`].
    /// Returns [`Error::Io`] when `writer` fails.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not stop Sonarr
    /// from acting on it, and leaves `writer` holding part of the body.
    pub async fn write_to<W>(self, writer: &mut W) -> Result<u64>
    where
        W: AsyncWrite + Unpin,
    {
        let client = self.client;
        let spec = self.into_spec()?;
        client
            .transport()
            .transfer(spec)
            .await?
            .write_to(writer)
            .await
    }

    /// The request as data, or the refusal of a body that could not be
    /// serialized.
    fn into_spec(self) -> Result<RequestSpec> {
        let body = self.body.transpose().map_err(|_unserializable| {
            Error::invalid_input("body", "the request body cannot be serialized as JSON")
        })?;
        let spec = RequestSpec::new(
            route(&self.method),
            self.method,
            ApiBase::Server,
            self.segments,
        )
        .query(&self.query);
        match body {
            Some(body) => spec.json(&body),
            None => Ok(spec),
        }
    }
}

/// The route template tracing and decode failures name for a raw request,
/// whose path is the caller's.
fn route(method: &Method) -> &'static str {
    match method.as_str() {
        "GET" => "GET /{path}",
        "POST" => "POST /{path}",
        "PUT" => "PUT /{path}",
        "DELETE" => "DELETE /{path}",
        _ => "/{path}",
    }
}
