//! Sends every request a [`SonarrClient`](crate::SonarrClient) makes and maps
//! every response it reads.
//!
//! [`Transport`] takes each [`RequestSpec`], appends its validated path
//! segments to a [`BaseUrl`], hands it to the client's backend, turns each
//! non-2xx status into an [`Error`], and records one tracing span per
//! request. The backend is the client's only [`reqwest::Client`], or with
//! the `test-util` feature an in-memory recorder.

use std::fmt;
use std::marker::PhantomData;
use std::net::IpAddr;
use std::str::FromStr;
use std::time::{Duration, Instant, SystemTime};

use bytes::Bytes;
use reqwest::header::{
    CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue, LOCATION, RETRY_AFTER, USER_AGENT,
};
use reqwest::{RequestBuilder, StatusCode};
use serde::de::{DeserializeOwned, DeserializeSeed};
use tokio::io::{AsyncWrite, AsyncWriteExt};
use url::Url;

use crate::error::{ConfigError, DEFAULT_RETRY_AFTER_SECS, DeserializationError, TimeoutKind};
use crate::redact::Secrets;
use crate::request_spec::{Body, RequestSpec};
use crate::{Error, Result};
use secrecy::{ExposeSecret, SecretString};

/// The `User-Agent` sent with every request.
const USER_AGENT_VALUE: &str = concat!("sonarr-rs/", env!("CARGO_PKG_VERSION"));

/// The header Sonarr reads the API key from.
const API_KEY_HEADER: HeaderName = HeaderName::from_static("x-api-key");

/// How long establishing a connection may take. Not configurable: a slow
/// connect means an unreachable server, whatever the request is.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// The most bytes of an error response body kept in [`Error::Api`].
const MAX_ERROR_BODY_BYTES: usize = 8192;

/// Appended to an error message whose body exceeded [`MAX_ERROR_BODY_BYTES`].
const TRUNCATION_MARKER: &str = "… (truncated)";

/// A Sonarr server's base URL: `http` or `https`, without user information,
/// query or fragment, and with a path that ends in `/`.
///
/// A path prefix is kept, so `http://host/sonarr` reaches the API under
/// `/sonarr/api`.
///
/// # Examples
///
/// ```
/// use sonarr_core::BaseUrl;
///
/// let base: BaseUrl = "http://localhost:8989/sonarr".parse()?;
/// assert_eq!(base.as_str(), "http://localhost:8989/sonarr/");
/// assert!("ftp://localhost".parse::<BaseUrl>().is_err());
/// assert!("http://user:pass@localhost".parse::<BaseUrl>().is_err());
/// assert!("http://localhost/?apikey=x".parse::<BaseUrl>().is_err());
/// # Ok::<(), sonarr_core::error::ConfigError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseUrl(Url);

impl BaseUrl {
    /// The normalised URL text, which always ends with `/`.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// True when the host is `localhost` or a loopback IP address.
    fn is_loopback(&self) -> bool {
        match self.0.host() {
            Some(url::Host::Domain(domain)) => domain.eq_ignore_ascii_case("localhost"),
            Some(url::Host::Ipv4(ip)) => IpAddr::V4(ip).is_loopback(),
            Some(url::Host::Ipv6(ip)) => IpAddr::V6(ip).is_loopback(),
            None => false,
        }
    }

    /// The URL `spec` requests: its path under this base, then its query.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for the field `path` when a segment is
    /// empty, `.` or `..`.
    fn join(&self, spec: &RequestSpec) -> Result<Url> {
        let mut url = self.0.clone();
        {
            // A `BaseUrl` is always hierarchical, so this always succeeds.
            let mut out = url.path_segments_mut().map_err(|()| refused_segment())?;
            out.pop_if_empty();
            match spec.base {
                ApiBase::Server => {}
                ApiBase::Root => {
                    out.push("api");
                }
                ApiBase::V3 => {
                    out.extend(["api", "v3"]);
                }
                #[cfg(feature = "v5")]
                ApiBase::V5 => {
                    out.extend(["api", "v5"]);
                }
            }
            push_checked(&mut out, spec.segments.iter().map(String::as_str))?;
        }
        if !spec.query.is_empty() {
            url.query_pairs_mut().extend_pairs(&spec.query);
        }
        Ok(url)
    }
}

/// Pushes each segment, percent-encoded, refusing one that would change the
/// path's meaning instead of naming a resource.
fn push_checked<'s>(
    out: &mut url::PathSegmentsMut<'_>,
    segments: impl Iterator<Item = &'s str>,
) -> Result<()> {
    for segment in segments {
        if matches!(segment, "" | "." | "..") {
            return Err(refused_segment());
        }
        out.push(segment);
    }
    Ok(())
}

fn refused_segment() -> Error {
    Error::invalid_input("path", "path segments must not be empty, \".\" or \"..\"")
}

impl TryFrom<&str> for BaseUrl {
    type Error = ConfigError;

    fn try_from(value: &str) -> std::result::Result<Self, ConfigError> {
        let invalid = |reason: &'static str| ConfigError::InvalidBaseUrl {
            value_kind: "base_url",
            reason: reason.into(),
        };
        let mut url = Url::parse(value).map_err(|error| ConfigError::InvalidBaseUrl {
            value_kind: "base_url",
            reason: error.to_string().into(),
        })?;
        if !matches!(url.scheme(), "http" | "https") || url.cannot_be_a_base() {
            return Err(invalid("only http and https URLs are supported"));
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(invalid(
                "it must not contain a user name or password; set the API key instead",
            ));
        }
        if url.query().is_some() || url.fragment().is_some() {
            return Err(invalid("it must not contain a query or fragment"));
        }
        url.path_segments_mut()
            .map_err(|()| invalid("API paths cannot be appended to it"))?
            .pop_if_empty()
            .push("");
        Ok(Self(url))
    }
}

impl FromStr for BaseUrl {
    type Err = ConfigError;

    fn from_str(value: &str) -> std::result::Result<Self, ConfigError> {
        Self::try_from(value)
    }
}

impl fmt::Display for BaseUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Where a request path starts on the server.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ApiBase {
    /// The base URL itself, where a raw request's segments start.
    Server,
    /// `/api`, which only `GET /api` uses.
    Root,
    /// `/api/v3`, which every other request uses.
    V3,
    /// `/api/v5`, which only the `v5` feature's methods use.
    #[cfg(feature = "v5")]
    V5,
}

/// How long one request may take.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    /// The limit for a JSON request, from connecting to reading the body.
    pub(crate) timeout: Duration,
    /// The limit for a download or upload.
    pub(crate) transfer_timeout: Duration,
}

/// What a [`Transport`] is built to send through, when not its own HTTP
/// client.
#[derive(Debug)]
pub(crate) enum BackendSource {
    /// An HTTP client built from the caller's settings.
    Http(Box<reqwest::ClientBuilder>),
    /// Canned responses, recording every request.
    #[cfg(feature = "test-util")]
    InMemory(crate::testing::InMemory),
}

/// What answers the requests a [`Transport`] sends.
#[derive(Debug)]
enum Backend {
    /// A Sonarr server over HTTP.
    Http(reqwest::Client),
    /// Canned responses, recording every request.
    #[cfg(feature = "test-util")]
    InMemory(crate::testing::InMemory),
}

/// Holds the connection, authentication and time limits shared by every
/// request from one client.
pub(crate) struct Transport {
    base: BaseUrl,
    backend: Backend,
    /// Holds the API key so error bodies that echo it can be redacted.
    secrets: Secrets,
    limits: Limits,
}

impl fmt::Debug for Transport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Transport")
            .field("base_url", &self.base.as_str())
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

impl Transport {
    /// Sends every request to `base` with `api_key` through `source`, or
    /// through an HTTP client built here when `source` is `None`. JSON
    /// requests are limited to `limits.timeout`, downloads and uploads to
    /// `limits.transfer_timeout`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`] when `api_key` is blank or is not a valid
    /// HTTP header value, and [`Error::Http`] when the HTTP client cannot be
    /// built.
    pub(crate) fn new(
        base: BaseUrl,
        api_key: &SecretString,
        limits: Limits,
        source: Option<BackendSource>,
    ) -> Result<Self> {
        if api_key.expose_secret().trim().is_empty() {
            return Err(ConfigError::BlankApiKey {
                source_name: "api_key".to_owned(),
            }
            .into());
        }
        let mut key_value = HeaderValue::from_str(api_key.expose_secret())
            .map_err(|_invalid| ConfigError::InvalidApiKeyHeader)?;
        key_value.set_sensitive(true);
        let backend = match source {
            None => Backend::Http(http_client(default_http(&base), key_value)?),
            Some(BackendSource::Http(builder)) => Backend::Http(http_client(*builder, key_value)?),
            #[cfg(feature = "test-util")]
            Some(BackendSource::InMemory(memory)) => Backend::InMemory(memory),
        };
        Ok(Self {
            base,
            backend,
            secrets: Secrets::new(api_key.clone()),
            limits,
        })
    }

    /// The configured base URL.
    pub(crate) fn base_url(&self) -> &BaseUrl {
        &self.base
    }

    /// The literal secrets output from this client is masked against.
    pub(crate) const fn secrets(&self) -> &Secrets {
        &self.secrets
    }

    /// Sends `spec` under the request timeout and returns its response when
    /// the status is 2xx.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub(crate) async fn send(&self, spec: RequestSpec) -> Result<Response> {
        self.execute(spec, TimeoutKind::Request).await
    }

    /// Sends `spec`, an upload or a download, under the transfer timeout and
    /// returns its response when the status is 2xx.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub(crate) async fn transfer(&self, spec: RequestSpec) -> Result<Response> {
        self.execute(spec, TimeoutKind::Transfer).await
    }

    /// Sends `spec` and maps a non-2xx status to its [`Error`]. The span and
    /// event carry the method, route template, status and elapsed time,
    /// never the URL or a body.
    #[tracing::instrument(skip_all, fields(method = %spec.method, route = spec.route))]
    async fn execute(&self, spec: RequestSpec, limit: TimeoutKind) -> Result<Response> {
        let url = self.base.join(&spec)?;
        let started = Instant::now();
        let sent = match &self.backend {
            Backend::Http(http) => self.send_http(http, spec, url, limit).await,
            #[cfg(feature = "test-util")]
            Backend::InMemory(memory) => memory.answer(spec, url).await,
        };
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let incoming = match sent {
            Ok(incoming) => incoming,
            Err(error) => {
                tracing::debug!(elapsed_ms, error = %error, "request failed");
                return Err(error);
            }
        };
        let status = incoming.status();
        tracing::debug!(status = status.as_u16(), elapsed_ms, "response received");
        let response = Response { incoming, limit };
        if status.is_success() {
            return Ok(response);
        }
        Err(self.status_error(response).await)
    }

    /// Sends `spec` to `url` through `http`, whose default headers carry the
    /// client's identity and API key.
    async fn send_http(
        &self,
        http: &reqwest::Client,
        spec: RequestSpec,
        url: Url,
        limit: TimeoutKind,
    ) -> Result<Incoming> {
        let timeout = match limit {
            TimeoutKind::Transfer => self.limits.transfer_timeout,
            TimeoutKind::Connect | TimeoutKind::Request => self.limits.timeout,
        };
        let request = http.request(spec.method, url).timeout(timeout);
        let request = with_body(request, spec.body)?;
        request
            .send()
            .await
            .map(Incoming::Http)
            .map_err(|error| classify(error, limit))
    }

    /// The [`Error`] for a non-2xx `response`.
    async fn status_error(&self, response: Response) -> Error {
        let status = response.incoming.status();
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Error::RateLimited {
                retry_after: retry_after(response.headers(), SystemTime::now()),
            };
        }
        if status.is_redirection() {
            return Error::Redirected {
                status: status.as_u16(),
                location: redirect_origin(&response.incoming),
            };
        }
        if status == StatusCode::UNAUTHORIZED {
            return Error::Authentication;
        }
        if status == StatusCode::FORBIDDEN {
            return Error::Forbidden;
        }
        // Reading past the cap by the key's length lets a key that straddles
        // the cut be masked whole before the text is cut.
        let cap = MAX_ERROR_BODY_BYTES.saturating_add(self.secrets.longest());
        match read_capped(response, cap).await {
            Ok(body) => Error::api(status.as_u16(), error_message(&body, &self.secrets)),
            Err(error) => error,
        }
    }
}

/// `request` carrying `body`.
///
/// # Errors
///
/// Returns [`Error::Http`] when the upload part cannot be built.
fn with_body(request: RequestBuilder, body: Body) -> Result<RequestBuilder> {
    Ok(match body {
        Body::None => request,
        Body::Json(bytes) => request
            .header(CONTENT_TYPE, HeaderValue::from_static("application/json"))
            .body(bytes),
        Body::Upload(upload) => {
            let stream =
                reqwest::Body::wrap_stream(tokio_util::io::ReaderStream::new(upload.reader));
            let part = reqwest::multipart::Part::stream(stream)
                .file_name(upload.file_name)
                .mime_str("application/octet-stream")
                .map_err(Error::transport)?;
            request.multipart(reqwest::multipart::Form::new().part(upload.field, part))
        }
    })
}

/// The HTTP client settings a [`Transport`] uses when the caller supplies
/// none.
fn default_http(base: &BaseUrl) -> reqwest::ClientBuilder {
    let builder = reqwest::Client::builder().connect_timeout(CONNECT_TIMEOUT);
    // A proxy cannot reach this machine's loopback interface on our
    // behalf, so routing a local Sonarr through one only breaks requests.
    if base.is_loopback() {
        builder.no_proxy()
    } else {
        builder
    }
}

/// Builds `builder` into a client that sends `api_key` and the crate's
/// `User-Agent` with every request and never follows a redirect.
///
/// # Errors
///
/// Returns [`Error::Http`] when the client cannot be built.
fn http_client(builder: reqwest::ClientBuilder, api_key: HeaderValue) -> Result<reqwest::Client> {
    let mut headers = HeaderMap::new();
    headers.insert(USER_AGENT, HeaderValue::from_static(USER_AGENT_VALUE));
    headers.insert(API_KEY_HEADER, api_key);
    // reqwest would forward the API key header to wherever a redirect
    // points, so redirects are never followed, whatever the caller set.
    builder
        .default_headers(headers)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(Error::transport)
}

/// A response from either backend, before its status is checked.
pub(crate) enum Incoming {
    /// A response from the server, its body still unread.
    Http(reqwest::Response),
    /// A response held in memory.
    #[cfg(feature = "test-util")]
    Buffered {
        status: StatusCode,
        headers: HeaderMap,
        url: Url,
        /// `None` once read.
        body: Option<Bytes>,
    },
}

impl Incoming {
    fn status(&self) -> StatusCode {
        match self {
            Self::Http(response) => response.status(),
            #[cfg(feature = "test-util")]
            Self::Buffered { status, .. } => *status,
        }
    }

    fn headers(&self) -> &HeaderMap {
        match self {
            Self::Http(response) => response.headers(),
            #[cfg(feature = "test-util")]
            Self::Buffered { headers, .. } => headers,
        }
    }

    /// The URL the response answered.
    fn url(&self) -> &Url {
        match self {
            Self::Http(response) => response.url(),
            #[cfg(feature = "test-util")]
            Self::Buffered { url, .. } => url,
        }
    }

    /// The next part of the body, or `None` at its end.
    async fn chunk(&mut self) -> std::result::Result<Option<Bytes>, reqwest::Error> {
        match self {
            Self::Http(response) => response.chunk().await,
            #[cfg(feature = "test-util")]
            Self::Buffered { body, .. } => Ok(body.take()),
        }
    }
}

/// A 2xx response, with the time limit that governs reading its body.
pub(crate) struct Response {
    incoming: Incoming,
    limit: TimeoutKind,
}

impl Response {
    /// The response headers.
    pub(crate) fn headers(&self) -> &HeaderMap {
        self.incoming.headers()
    }

    /// The next part of the body, or `None` at its end.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Timeout`] or [`Error::Http`] when the body cannot be
    /// read.
    async fn chunk(&mut self) -> Result<Option<Bytes>> {
        let limit = self.limit;
        self.incoming
            .chunk()
            .await
            .map_err(|error| classify(error, limit))
    }

    /// The whole body.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Timeout`] or [`Error::Http`] when the body cannot be
    /// read.
    pub(crate) async fn bytes(mut self) -> Result<Bytes> {
        let mut body = Vec::new();
        while let Some(chunk) = self.chunk().await? {
            body.extend_from_slice(&chunk);
        }
        Ok(Bytes::from(body))
    }

    /// Decodes the body as `T`, reading an empty body as JSON `null`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Timeout`] or [`Error::Http`] when the body cannot be
    /// read and [`Error::Deserialization`] naming `route` when it cannot be
    /// decoded as `T`.
    pub(crate) async fn json<T: DeserializeOwned>(self, route: &'static str) -> Result<T> {
        let bytes = self.bytes().await?;
        decode(&bytes, route, PhantomData::<T>)
    }

    /// [`json`](Self::json), decoding the body with `seed`.
    ///
    /// # Errors
    ///
    /// As [`json`](Self::json).
    pub(crate) async fn json_seed<S, T>(self, route: &'static str, seed: S) -> Result<T>
    where
        S: for<'de> DeserializeSeed<'de, Value = T>,
    {
        let bytes = self.bytes().await?;
        decode(&bytes, route, seed)
    }

    /// Streams the body into `writer` chunk by chunk and returns the number
    /// of bytes written.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Timeout`] or [`Error::Http`] when the body cannot be
    /// read and [`Error::Io`] when `writer` fails.
    pub(crate) async fn write_to<W: AsyncWrite + Unpin>(mut self, writer: &mut W) -> Result<u64> {
        let mut written = 0_u64;
        while let Some(chunk) = self.chunk().await? {
            writer.write_all(&chunk).await.map_err(Error::Io)?;
            written = written.saturating_add(u64::try_from(chunk.len()).unwrap_or(u64::MAX));
        }
        writer.flush().await.map_err(Error::Io)?;
        Ok(written)
    }
}

/// Decodes the whole of `body` with `seed`, reading an empty body as JSON
/// `null`.
fn decode<'de, S: DeserializeSeed<'de>>(
    body: &'de [u8],
    route: &'static str,
    seed: S,
) -> Result<S::Value> {
    let json = if body.is_empty() { b"null" } else { body };
    let mut deserializer = serde_json::Deserializer::from_slice(json);
    seed.deserialize(&mut deserializer)
        .and_then(|value| deserializer.end().map(|()| value))
        .map_err(|source| deserialization(route, source))
}

/// An [`Error::Deserialization`] naming `route`.
pub(crate) fn deserialization(route: &'static str, source: serde_json::Error) -> Error {
    Error::Deserialization {
        endpoint: route,
        source: DeserializationError::from(source),
    }
}

/// Classifies a transport failure, naming `limit` when the overall time limit
/// elapsed.
fn classify(error: reqwest::Error, limit: TimeoutKind) -> Error {
    let error = Error::transport(error);
    if matches!(
        error,
        Error::Timeout {
            kind: TimeoutKind::Request
        }
    ) {
        return Error::Timeout { kind: limit };
    }
    error
}

/// Reads `response`'s body chunk by chunk, keeping at most one byte past
/// `cap` so an oversized body is detected without being read completely.
async fn read_capped(mut response: Response, cap: usize) -> Result<Vec<u8>> {
    let wanted = cap.saturating_add(1);
    let mut body = Vec::new();
    while body.len() < wanted {
        let Some(chunk) = response.chunk().await? else {
            break;
        };
        let take = wanted.saturating_sub(body.len()).min(chunk.len());
        body.extend_from_slice(chunk.get(..take).unwrap_or_default());
    }
    Ok(body)
}

/// The [`Error::Api`] message for an error body read by [`read_capped`]:
/// lossy UTF-8 with secrets redacted, cut to [`MAX_ERROR_BODY_BYTES`] on a
/// character boundary and marked when the body was longer.
fn error_message(body: &[u8], secrets: &Secrets) -> String {
    let truncated = body.len() > MAX_ERROR_BODY_BYTES;
    let mut bytes = body;
    if truncated
        && let Err(error) = std::str::from_utf8(bytes)
        && error.error_len().is_none()
    {
        // The read stopped inside a multi-byte character; drop its start.
        bytes = bytes.get(..error.valid_up_to()).unwrap_or_default();
    }
    let text = String::from_utf8_lossy(bytes);
    let mut message = secrets.redact_text(&text).into_owned();
    if truncated {
        message.truncate(message.floor_char_boundary(MAX_ERROR_BODY_BYTES));
        message.push_str(TRUNCATION_MARKER);
    }
    message
}

/// A 429's wait from its `Retry-After` header, as delta-seconds or as an HTTP
/// date relative to `now`, or the crate default when the header is missing or
/// unparsable.
fn retry_after(headers: &HeaderMap, now: SystemTime) -> Duration {
    headers
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| parse_retry_after(value.trim(), now))
        .unwrap_or(Duration::from_secs(DEFAULT_RETRY_AFTER_SECS))
}

/// Parses delta-seconds, or an HTTP date as the time left until it (zero when
/// it has passed).
fn parse_retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    if let Ok(seconds) = value.parse::<u64>() {
        return Some(Duration::from_secs(seconds));
    }
    let at = jiff::fmt::rfc2822::DateTimeParser::new()
        .parse_timestamp(value)
        .ok()?;
    let at = SystemTime::try_from(at).ok()?;
    Some(at.duration_since(now).unwrap_or_default())
}

/// Scheme, host and port of a redirect's `Location`, resolved against the
/// request URL. The path and query are dropped because they can carry secrets.
fn redirect_origin(response: &Incoming) -> Option<String> {
    let location = response.headers().get(LOCATION)?.to_str().ok()?;
    let origin = response.url().join(location).ok()?.origin();
    origin.is_tuple().then(|| origin.ascii_serialization())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use reqwest::Method;

    use super::{ApiBase, BaseUrl, parse_retry_after};
    use crate::Error;
    use crate::request_spec::RequestSpec;

    fn base(value: &str) -> BaseUrl {
        BaseUrl::try_from(value).unwrap()
    }

    fn get(base: ApiBase, segments: &[&str]) -> RequestSpec {
        RequestSpec::new(
            "GET /x",
            Method::GET,
            base,
            segments.iter().map(|&segment| segment.to_owned()).collect(),
        )
    }

    #[test]
    fn base_url_refuses_other_schemes_user_info_and_queries() {
        for value in [
            "ftp://sonarr.test",
            "http://u:p@sonarr.test",
            "http://u@sonarr.test",
            "http://sonarr.test/?q",
            "http://sonarr.test/#f",
            "mailto:sonarr@example.test",
            "not a url",
        ] {
            assert!(BaseUrl::try_from(value).is_err(), "{value}");
        }
    }

    #[test]
    fn base_url_normalises_the_trailing_slash_and_keeps_the_prefix() {
        assert_eq!(base("http://h").as_str(), "http://h/");
        assert_eq!(base("http://h/sonarr").as_str(), "http://h/sonarr/");
        assert_eq!(base("http://h/sonarr/").to_string(), "http://h/sonarr/");
        assert_eq!(
            "https://h:8989/".parse::<BaseUrl>().unwrap().as_str(),
            "https://h:8989/"
        );
    }

    #[test]
    fn paths_append_under_the_prefix_percent_encoded() {
        let url = base("http://h/sonarr/")
            .join(&get(ApiBase::V3, &["series", "a b"]).query(&[("k", "v")]))
            .unwrap();
        assert_eq!(url.as_str(), "http://h/sonarr/api/v3/series/a%20b?k=v");
        let root = base("http://h").join(&get(ApiBase::Root, &[])).unwrap();
        assert_eq!(root.as_str(), "http://h/api");
        let server = base("http://h/sonarr")
            .join(&get(ApiBase::Server, &["api", "v5", "x"]))
            .unwrap();
        assert_eq!(server.as_str(), "http://h/sonarr/api/v5/x");
    }

    #[test]
    fn dot_dot_and_empty_segments_are_refused() {
        for path in [
            &["series", "..", "x"][..],
            &[".", "x"],
            &["a", "", "b"],
            &["a", ""],
        ] {
            let error = base("http://h").join(&get(ApiBase::V3, path)).unwrap_err();
            assert!(
                matches!(&error, Error::InvalidInput { field, .. } if field == "path"),
                "{path:?}: {error:?}"
            );
        }
    }

    #[test]
    fn loopback_hosts_are_recognised() {
        for value in [
            "http://localhost:8989",
            "http://LOCALHOST",
            "http://127.0.0.1",
            "http://127.4.5.6",
            "http://[::1]:8989",
        ] {
            assert!(base(value).is_loopback(), "{value}");
        }
        for value in ["http://sonarr.test", "http://10.0.0.1", "http://[::2]"] {
            assert!(!base(value).is_loopback(), "{value}");
        }
    }

    #[test]
    fn retry_after_reads_seconds_and_http_dates() {
        let now = SystemTime::try_from(
            jiff::fmt::rfc2822::DateTimeParser::new()
                .parse_timestamp("Wed, 21 Oct 2015 07:28:00 GMT")
                .unwrap(),
        )
        .unwrap();
        assert_eq!(parse_retry_after("7", now), Some(Duration::from_secs(7)));
        assert_eq!(
            parse_retry_after("Wed, 21 Oct 2015 07:28:30 GMT", now),
            Some(Duration::from_secs(30))
        );
        assert_eq!(
            parse_retry_after("Wed, 21 Oct 2015 07:00:00 GMT", now),
            Some(Duration::ZERO)
        );
        assert_eq!(parse_retry_after("soon", now), None);
        assert_eq!(parse_retry_after("-1", now), None);
    }
}
