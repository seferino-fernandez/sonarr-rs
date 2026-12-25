//! Defines failures returned by `sonarr-core` operations.
//!
//! All fallible operations return [`Error`](enum@Error) through the crate-level
//! [`crate::Result`] alias.

use std::borrow::Cow;
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;
use serde_json::error::Category;
use thiserror::Error;

/// Retry-after used for a 429 whose `Retry-After` header is missing or is
/// neither delta-seconds nor an HTTP date.
pub(crate) const DEFAULT_RETRY_AFTER_SECS: u64 = 60;

/// Specializes [`std::result::Result`] with the crate's [`Error`](enum@Error) type.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors returned by `sonarr-core`.
///
/// A variant either shows its inner error in its message or returns it from
/// [`std::error::Error::source`], never both, so a chain printer such as
/// anyhow's `{:#}` prints each cause once. [`Error::public_message`] gives
/// text that is safe to show to an end user.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum Error {
    /// The HTTP transport failed while connecting, sending, or reading a
    /// body. The cause, with any URL removed, is the error's source.
    #[error("HTTP transport error")]
    Http(#[source] HttpError),

    /// Sonarr did not answer within a configured time limit.
    #[error("{}", display_timeout(*kind))]
    Timeout {
        /// The limit that elapsed.
        kind: TimeoutKind,
    },

    /// The server answered with a 3xx. Redirects are never followed, because
    /// the API key header would go to wherever the server points.
    #[error("{}", display_redirected(*status, location.as_deref()))]
    Redirected {
        /// HTTP status code.
        status: u16,
        /// Scheme, host and port of the `Location` header, without its path or
        /// query, or `None` when the header is missing or unparsable.
        location: Option<String>,
    },

    /// Sonarr rejected the API key with HTTP 401.
    #[error(
        "authentication failed (401); check SONARR_API_KEY, SONARR_API_KEY_FILE, \
         --api-key, or api_key in config.toml"
    )]
    Authentication(ApiError),

    /// Sonarr, or a proxy in front of it, refused the request with HTTP 403.
    #[error("Sonarr refused the request (403); check the API key and any reverse-proxy rules")]
    Forbidden(ApiError),

    /// A resource-addressed request returned HTTP 404.
    #[error("{kind} {id} not found.")]
    NotFound {
        /// User-facing resource noun.
        kind: &'static str,
        /// Resource identifier.
        id: String,
        /// Sonarr's answer, or `None` when the client itself found no match.
        response: Option<ApiError>,
    },

    /// The API returned a non-success status that no other variant describes.
    #[error("{0}")]
    Api(ApiError),

    /// The API returned HTTP 429. Honor `retry_after` before retrying.
    #[error("rate limited; retry after {}s", retry_after.as_secs())]
    RateLimited {
        /// Time to wait before retrying.
        retry_after: Duration,
        /// Sonarr's answer.
        response: ApiError,
    },

    /// A local check refused the input before any request was sent.
    #[error("invalid request: {message}")]
    InvalidInput {
        /// The refused field or key paths, comma-separated.
        field: Cow<'static, str>,
        /// Why the input was refused, naming the field or key paths. It never
        /// holds a secret value.
        message: Cow<'static, str>,
    },

    /// A successful response body did not match the expected JSON shape.
    #[error("could not decode the response from {endpoint}")]
    Deserialization {
        /// The route template, such as `GET /api/v3/series/{id}`.
        endpoint: &'static str,
        /// Where decoding failed and what kind of failure it was.
        #[source]
        source: DeserializationError,
    },

    /// Configuration is invalid or conflicting.
    #[error(transparent)]
    Config(ConfigError),

    /// A local I/O operation failed.
    #[error("I/O error")]
    Io(#[source] std::io::Error),

    /// No API key was provided by any source.
    #[error(
        "no API key configured; set SONARR_API_KEY, SONARR_API_KEY_FILE, \
         --api-key, or api_key in config.toml"
    )]
    MissingApiKey,

    /// The connected server is too old for the requested capability, so the
    /// request was not sent.
    ///
    /// The `v5` feature's methods return this when the server reports a
    /// version below Sonarr v5. `found` is the version the server reported:
    /// its application version, or else its current API version.
    #[error("{}", display_unsupported(needs, found.as_deref()))]
    Unsupported {
        /// What the capability requires, such as `"Sonarr v5"`.
        needs: &'static str,
        /// The version the server reported, or `None` when it could not be
        /// detected.
        found: Option<String>,
    },

    /// A bulk delete sent in several requests failed after some of them succeeded.
    #[error("bulk delete failed after deleting ids {deleted_ids:?}")]
    PartialBulkDelete {
        /// Ids whose delete requests already succeeded, in send order. Plain
        /// integers, because this error is shared by bulk deletes of every
        /// resource kind.
        deleted_ids: Vec<i32>,
        /// The error from the request that failed.
        #[source]
        source: Box<Error>,
    },

    /// A command Sonarr ran finished with status `failed`.
    #[error("command {command_id} failed: {message}")]
    CommandFailed {
        /// The command's id.
        command_id: crate::models::CommandId,
        /// The command's message, as Sonarr reported it.
        message: String,
    },

    /// A command Sonarr ran stopped without completing, such as when it was
    /// aborted or cancelled.
    #[error("command {command_id} ended with status {status}")]
    CommandAborted {
        /// The command's id.
        command_id: crate::models::CommandId,
        /// The command's final status, as Sonarr reported it.
        status: String,
    },

    /// A command did not finish within the time the caller waited for it.
    /// It may still be running.
    #[error("command {command_id} did not finish within {}s", timeout.as_secs())]
    CommandTimedOut {
        /// The command's id.
        command_id: crate::models::CommandId,
        /// How long the caller waited.
        timeout: Duration,
    },
}

const _: fn() = || {
    fn assert<T: Send + Sync + 'static>() {}
    assert::<Error>();
};

impl Error {
    /// The error for a `status` that is neither a success, a redirect nor a
    /// 429, answered with an already capped body.
    pub(crate) fn api(status: u16, message: String) -> Self {
        let response = ApiError::new(status, message);
        match status {
            401 => Self::Authentication(response),
            403 => Self::Forbidden(response),
            _ => Self::Api(response),
        }
    }

    /// Builds an [`Error::InvalidInput`].
    pub(crate) fn invalid_input(
        field: impl Into<Cow<'static, str>>,
        message: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self::InvalidInput {
            field: field.into(),
            message: message.into(),
        }
    }

    /// Classifies a transport failure, dropping its URL, which can carry
    /// credentials in its query or userinfo.
    pub(crate) fn transport(error: reqwest::Error) -> Self {
        if error.is_timeout() {
            let kind = if error.is_connect() {
                TimeoutKind::Connect
            } else {
                TimeoutKind::Request
            };
            return Self::Timeout { kind };
        }
        Self::Http(HttpError(error.without_url()))
    }

    /// True for [`Error::NotFound`] or an [`Error::Api`] carrying HTTP 404.
    /// An [`Error::PartialBulkDelete`] remains false, regardless of its source.
    ///
    /// # Examples
    ///
    /// ```
    /// use sonarr_core::Error;
    /// use sonarr_core::testing::api_error;
    ///
    /// let error = Error::NotFound { kind: "Series", id: "7".to_owned(), response: None };
    /// assert!(error.is_not_found());
    /// assert!(!api_error(401, "").is_not_found());
    /// ```
    pub fn is_not_found(&self) -> bool {
        matches!(self, Self::NotFound { .. }) || matches!(self, Self::Api(api) if api.status == 404)
    }

    /// True when Sonarr may have acted on the request even though the call
    /// failed: a request or transfer timeout, a transport failure after the
    /// connection was made, a 5xx answer, a successful answer that could not
    /// be decoded, or a bulk delete that already deleted some ids. Check the
    /// server's state before retrying a non-idempotent call that failed this
    /// way.
    ///
    /// The error does not say whether the call would have changed anything, so
    /// ignore this for a call that only reads.
    ///
    /// # Examples
    ///
    /// ```
    /// use sonarr_core::Error;
    /// use sonarr_core::error::TimeoutKind;
    /// use sonarr_core::testing::api_error;
    ///
    /// assert!(Error::Timeout { kind: TimeoutKind::Request }.outcome_unknown());
    /// assert!(!Error::Timeout { kind: TimeoutKind::Connect }.outcome_unknown());
    /// assert!(!api_error(401, "").outcome_unknown());
    /// ```
    pub fn outcome_unknown(&self) -> bool {
        match self {
            Self::Timeout { kind } => match kind {
                TimeoutKind::Connect => false,
                TimeoutKind::Request | TimeoutKind::Transfer => true,
            },
            Self::Http(error) => !error.0.is_connect() && !error.0.is_builder(),
            Self::Api(api) => api.status >= 500,
            Self::Deserialization { .. } | Self::PartialBulkDelete { .. } => true,
            Self::Redirected { .. }
            | Self::Authentication(_)
            | Self::Forbidden(_)
            | Self::NotFound { .. }
            | Self::RateLimited { .. }
            | Self::InvalidInput { .. }
            | Self::Config(_)
            | Self::Io(_)
            | Self::MissingApiKey
            | Self::Unsupported { .. }
            | Self::CommandFailed { .. }
            | Self::CommandAborted { .. }
            | Self::CommandTimedOut { .. } => false,
        }
    }

    /// Text that is safe to log. To show an error to a user, use
    /// [`user_message`](Self::user_message), which adds what Sonarr said.
    ///
    /// It never contains a URL, a response body or decoder text. A transport
    /// failure keeps its cause kind, such as "connection refused", "DNS
    /// lookup failed" or "TLS handshake failed"; an [`Error::Api`] keeps only
    /// its status, and an [`Error::CommandFailed`] only the command's id. Other
    /// variants keep their [`Display`](fmt::Display) text.
    ///
    /// # Examples
    ///
    /// ```
    /// use sonarr_core::Error;
    ///
    /// assert_eq!(
    ///     Error::NotFound { kind: "Series", id: "7".to_owned(), response: None }.public_message(),
    ///     "Series 7 not found."
    /// );
    /// ```
    pub fn public_message(&self) -> Cow<'_, str> {
        match self {
            Self::Http(error) => Cow::Owned(format!(
                "cannot reach Sonarr: {}",
                transport_cause(&error.0)
            )),
            Self::Api(api) => Cow::Owned(format!(
                "Sonarr API request failed with status {}",
                api.status
            )),
            Self::Deserialization { endpoint, .. } => Cow::Owned(format!(
                "Sonarr returned an unexpected response from {endpoint}"
            )),
            Self::Io(source) => Cow::Owned(format!("I/O error: {}", source.kind())),
            Self::CommandFailed { command_id, .. } => {
                Cow::Owned(format!("command {command_id} failed"))
            }
            Self::PartialBulkDelete {
                deleted_ids,
                source,
            } => Cow::Owned(format!(
                "bulk delete failed after deleting ids {deleted_ids:?}: {}",
                source.public_message()
            )),
            Self::Timeout { .. }
            | Self::Redirected { .. }
            | Self::Authentication(_)
            | Self::Forbidden(_)
            | Self::NotFound { .. }
            | Self::RateLimited { .. }
            | Self::InvalidInput { .. }
            | Self::Config(_)
            | Self::MissingApiKey
            | Self::Unsupported { .. }
            | Self::CommandAborted { .. }
            | Self::CommandTimedOut { .. } => Cow::Owned(self.to_string()),
        }
    }
}

impl Error {
    /// What Sonarr itself said about the failure, as it wrote it, or `None`
    /// when it said nothing.
    ///
    /// For an error response it is the body's message when the body is JSON with
    /// one: its `message`, `detail` or `error`, the `errorMessage` of each
    /// entry of its `errors` list or of the body itself, the texts of an
    /// `errors` object keyed by field, or its `title` when it has no `errors`.
    /// Otherwise it is the whole body, cut to its first 8192 bytes and marked
    /// `… (truncated)` when longer. For a failed
    /// command it is the command's message, and for a partial bulk delete what
    /// Sonarr said about the request that failed.
    ///
    /// It can quote a rejected value or a URL, so do not log it.
    ///
    /// # Examples
    ///
    /// ```
    /// use sonarr_core::testing::api_error;
    ///
    /// let error = api_error(400, r#"[{"errorMessage": "Path is invalid"}]"#);
    /// assert_eq!(error.sonarr_message().as_deref(), Some("Path is invalid"));
    /// let error = api_error(502, "Bad Gateway");
    /// assert_eq!(error.sonarr_message().as_deref(), Some("Bad Gateway"));
    /// assert_eq!(api_error(500, "").sonarr_message(), None);
    /// ```
    #[must_use]
    pub fn sonarr_message(&self) -> Option<Cow<'_, str>> {
        match self {
            Self::Api(response)
            | Self::Authentication(response)
            | Self::Forbidden(response)
            | Self::RateLimited { response, .. }
            | Self::NotFound {
                response: Some(response),
                ..
            } => response.reason(),
            Self::CommandFailed { message, .. } => Some(Cow::Borrowed(message)),
            Self::PartialBulkDelete { source, .. } => source.sonarr_message(),
            Self::NotFound { response: None, .. }
            | Self::Http(_)
            | Self::Timeout { .. }
            | Self::Redirected { .. }
            | Self::InvalidInput { .. }
            | Self::Deserialization { .. }
            | Self::Config(_)
            | Self::Io(_)
            | Self::MissingApiKey
            | Self::Unsupported { .. }
            | Self::CommandAborted { .. }
            | Self::CommandTimedOut { .. } => None,
        }
    }

    /// Text to show to an end user, such as a CLI user or an MCP client: the
    /// [`public_message`](Self::public_message), then what Sonarr said, if it
    /// said anything. Log `public_message` instead.
    ///
    /// # Examples
    ///
    /// ```
    /// use sonarr_core::testing::api_error;
    ///
    /// assert_eq!(
    ///     api_error(500, r#"{"message": "disk full"}"#).user_message(),
    ///     "Sonarr API request failed with status 500: disk full"
    /// );
    /// ```
    #[must_use]
    pub fn user_message(&self) -> String {
        let public = self.public_message();
        match self.sonarr_message() {
            Some(said) => format!("{}: {said}", public.trim_end_matches('.')),
            None => public.into_owned(),
        }
    }
}

impl From<ConfigError> for Error {
    fn from(error: ConfigError) -> Self {
        Self::Config(error)
    }
}

/// Lets a conversion that cannot fail, such as a [`BaseUrl`](crate::BaseUrl)
/// into itself, stand where a fallible one is accepted.
impl From<std::convert::Infallible> for Error {
    fn from(never: std::convert::Infallible) -> Self {
        match never {}
    }
}

/// A transport failure, with any URL removed.
///
/// Its [`Display`](fmt::Display) is the failure's own message; the deeper
/// causes, such as the I/O error behind a refused connection, are its
/// [`source`](std::error::Error::source) chain.
#[derive(Debug)]
pub struct HttpError(reqwest::Error);

impl HttpError {
    /// True when the failure happened while connecting, including DNS and TLS
    /// failures.
    pub fn is_connect(&self) -> bool {
        self.0.is_connect()
    }
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl std::error::Error for HttpError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.0.source()
    }
}

/// Names the time limit an [`Error::Timeout`] exceeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TimeoutKind {
    /// Establishing the connection took longer than the connect limit.
    Connect,
    /// The whole request took longer than the request limit.
    Request,
    /// A streamed transfer took longer than the transfer limit.
    Transfer,
}

fn display_timeout(kind: TimeoutKind) -> &'static str {
    match kind {
        TimeoutKind::Connect => "timed out connecting to Sonarr",
        TimeoutKind::Request => "Sonarr did not answer within the request timeout",
        TimeoutKind::Transfer => "Sonarr did not finish the transfer within the transfer timeout",
    }
}

/// The kind of transport failure [`Error::public_message`] names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TransportCause {
    ConnectionRefused,
    DnsLookup,
    TlsHandshake,
    Connect,
    Request,
}

impl fmt::Display for TransportCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ConnectionRefused => "connection refused",
            Self::DnsLookup => "DNS lookup failed",
            Self::TlsHandshake => "TLS handshake failed",
            Self::Connect => "could not connect",
            Self::Request => "request failed",
        })
    }
}

/// Classifies a transport failure by walking its source chain.
///
/// An `io::Error`'s `source` skips the error it wraps, which is where the TLS
/// stack and the resolver put theirs, so the walk steps into it instead.
fn transport_cause(error: &(dyn std::error::Error + 'static)) -> TransportCause {
    let mut dns = false;
    let mut tls = false;
    let mut connect = false;
    let mut next = Some(error);
    while let Some(current) = next {
        next = current.source();
        if let Some(io) = current.downcast_ref::<std::io::Error>() {
            if io.kind() == std::io::ErrorKind::ConnectionRefused {
                return TransportCause::ConnectionRefused;
            }
            if let Some(inner) = io.get_ref() {
                next = Some(inner);
            }
        }
        if let Some(reqwest) = current.downcast_ref::<reqwest::Error>() {
            connect |= reqwest.is_connect();
        }
        let text = current.to_string().to_ascii_lowercase();
        dns |= text.contains("dns error") || text.contains("failed to lookup address");
        tls |= ["tls", "certificate", "handshake"]
            .iter()
            .any(|marker| text.contains(marker));
    }
    if dns {
        TransportCause::DnsLookup
    } else if tls {
        TransportCause::TlsHandshake
    } else if connect {
        TransportCause::Connect
    } else {
        TransportCause::Request
    }
}

/// Sonarr's answer to a request that failed: its status and body. Every
/// [`enum@Error`] variant for an error status except a redirect holds one.
///
/// It quotes the response body as Sonarr sent it, so its `Display` and
/// `Debug` text can hold whatever the body held; log
/// [`Error::public_message`] instead. Only the client builds one, after
/// cutting the body to its first 8192 bytes:
///
/// ```compile_fail,E0451
/// let error = sonarr_core::error::ApiError {
///     status: 500,
///     message: String::from("body"),
/// };
/// ```
#[derive(Debug, Clone)]
pub struct ApiError {
    status: u16,
    message: String,
}

impl ApiError {
    /// A response with `status` and an already capped body.
    pub(crate) fn new(status: u16, message: String) -> Self {
        Self { status, message }
    }

    /// The HTTP status code.
    pub fn status(&self) -> u16 {
        self.status
    }

    /// The response body as text, cut to its first 8192 bytes and
    /// marked `… (truncated)` when longer.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The body's own message when it is JSON with one, or else the whole body;
    /// `None` when that is blank.
    fn reason(&self) -> Option<Cow<'_, str>> {
        let body = self.message.trim();
        serde_json::from_str(body)
            .ok()
            .and_then(|body: Value| json_message(&body))
            .map(Cow::Owned)
            .or(Some(Cow::Borrowed(body)))
            .filter(|reason| !reason.trim().is_empty())
    }
}

/// The message in a JSON error body: its `message`, `detail` or `error`, the
/// `errorMessage` of each entry of its `errors` list or of the body itself, the
/// texts of an `errors` object keyed by field, or its `title` when it has no
/// `errors`.
fn json_message(body: &Value) -> Option<String> {
    ["message", "detail", "error"]
        .into_iter()
        .find_map(|key| body.get(key).and_then(Value::as_str).map(str::to_owned))
        .or_else(|| {
            let errors = body.get("errors");
            let messages: Vec<&str> = if let Some(Value::Object(by_field)) = errors {
                by_field
                    .values()
                    .filter_map(Value::as_array)
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect()
            } else {
                errors
                    .unwrap_or(body)
                    .as_array()?
                    .iter()
                    .filter_map(|entry| entry.get("errorMessage").and_then(Value::as_str))
                    .collect()
            };
            (!messages.is_empty()).then(|| messages.join("; "))
        })
        .or_else(|| match (body.get("title"), body.get("errors")) {
            (Some(Value::String(title)), None) => Some(title.clone()),
            _ => None,
        })
}

/// Shows the body's `message`, `detail`, `error.message`, or (on 404 only)
/// `title` when it is JSON; otherwise the raw body, or the status alone when
/// the body is empty.
impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let status = self.status;
        let body = self.message.as_str();
        if let Ok(parsed) = serde_json::from_str::<Value>(body) {
            if let Some(message) = parsed
                .get("message")
                .or_else(|| parsed.get("detail"))
                .and_then(Value::as_str)
            {
                return write!(f, "API error ({status}): {message}");
            }
            if let Some(message) = parsed
                .get("error")
                .and_then(|error| error.get("message"))
                .and_then(Value::as_str)
            {
                return write!(f, "API error ({status}): {message}");
            }
            // Sonarr's not-found problem+json carries `title` and no `detail`.
            // A 400 validation body keeps its useful `errors` in the raw body.
            if status == 404
                && let Some(title) = parsed.get("title").and_then(Value::as_str)
            {
                return write!(f, "API error (404): {title}");
            }
        }
        if body.trim().is_empty() {
            return write!(f, "API error ({status})");
        }
        write!(f, "API error ({status}): {body}")
    }
}

/// Why configuration could not be loaded or used.
///
/// No variant quotes a configured value, because a value such as a base URL
/// or a config-file line can carry a credential.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ConfigError {
    /// No base URL was given to a client builder.
    #[error("no base URL is set")]
    MissingBaseUrl,

    /// A base URL could not be used.
    #[error("{value_kind} is not a usable base URL: {reason}")]
    InvalidBaseUrl {
        /// The setting that held the URL, such as `base_url`.
        value_kind: &'static str,
        /// Why it could not be used.
        reason: Cow<'static, str>,
    },

    /// A file named by the configuration could not be read.
    #[error("cannot read {name} {}", path.display())]
    ReadFile {
        /// What the file holds, such as `config file` or `api_key_file`.
        name: &'static str,
        /// The file's path.
        path: PathBuf,
        /// Why it could not be read.
        #[source]
        source: std::io::Error,
    },

    /// The config file is not valid TOML for the expected shape.
    #[error("invalid TOML in {}{}", path.display(), display_line(*line))]
    Toml {
        /// The config file's path.
        path: PathBuf,
        /// The one-based line of the error, when known.
        line: Option<usize>,
    },

    /// The config file contains a key outside the core schema.
    #[error("invalid TOML in {} at line {line}: {message}", path.display())]
    UnknownKey {
        /// The config file's path.
        path: PathBuf,
        /// The one-based line of the key.
        line: usize,
        /// The parser's message naming the unknown and expected keys.
        message: String,
    },

    /// A binary could not decode its config table.
    #[error("invalid [{table}] table{}", message.as_ref().map_or_else(String::new, |message| format!(": {message}")))]
    InvalidExtension {
        /// The table name without brackets.
        table: &'static str,
        /// The parser's message for an unknown key.
        message: Option<String>,
    },

    /// Two settings that exclude each other are both set.
    #[error("set either {first} or {second}, not both")]
    ConflictingKeys {
        /// The first setting.
        first: &'static str,
        /// The second setting.
        second: &'static str,
    },

    /// The winning API key source is empty or whitespace-only.
    #[error("{source_name} is blank")]
    BlankApiKey {
        /// The source, such as `SONARR_API_KEY` or `api_key_file (<path>)`.
        source_name: String,
    },

    /// An environment variable holds a value without the expected form.
    #[error("invalid {var}: {reason}")]
    InvalidEnv {
        /// The variable's name.
        var: &'static str,
        /// The form it must have.
        reason: &'static str,
    },

    /// A config-file setting holds a value without the expected form.
    #[error("invalid {key}: {reason}")]
    InvalidValue {
        /// The setting's name.
        key: &'static str,
        /// The form it must have.
        reason: &'static str,
    },

    /// The API key is not a valid HTTP header value.
    #[error("the API key is not a valid HTTP header value")]
    InvalidApiKeyHeader,
}

fn display_line(line: Option<usize>) -> String {
    line.map_or_default(|line| format!(" at line {line}"))
}

/// Where a response body stopped matching the expected JSON, and what kind
/// of mismatch it was.
///
/// It never holds text from the body: serde's own message, which quotes
/// values and field names, is dropped.
///
/// # Examples
///
/// ```
/// use sonarr_core::error::DeserializationError;
///
/// let source = serde_json::from_str::<Vec<u8>>(r#""hunter2""#).unwrap_err();
/// let error = DeserializationError::from(source);
/// assert_eq!(
///     error.to_string(),
///     "the JSON data does not match the expected type at line 1 column 9"
/// );
/// assert!(!format!("{error:?}").contains("hunter2"));
/// ```
#[derive(Debug, Clone)]
pub struct DeserializationError {
    category: DecodeCategory,
    line: usize,
    column: usize,
}

#[derive(Debug, Clone, Copy)]
enum DecodeCategory {
    Io,
    Syntax,
    Data,
    Eof,
}

impl DeserializationError {
    /// The one-based line where decoding failed, or zero when unknown.
    pub fn line(&self) -> usize {
        self.line
    }

    /// The one-based column where decoding failed, or zero when unknown.
    pub fn column(&self) -> usize {
        self.column
    }
}

impl From<serde_json::Error> for DeserializationError {
    fn from(error: serde_json::Error) -> Self {
        let category = match error.classify() {
            Category::Io => DecodeCategory::Io,
            Category::Syntax => DecodeCategory::Syntax,
            Category::Data => DecodeCategory::Data,
            Category::Eof => DecodeCategory::Eof,
        };
        Self {
            category,
            line: error.line(),
            column: error.column(),
        }
    }
}

impl fmt::Display for DeserializationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.category {
            DecodeCategory::Io => "the body could not be read as JSON",
            DecodeCategory::Syntax => "the body is not valid JSON",
            DecodeCategory::Data => "the JSON data does not match the expected type",
            DecodeCategory::Eof => "the JSON ends early",
        })?;
        if self.line > 0 {
            write!(f, " at line {} column {}", self.line, self.column)?;
        }
        Ok(())
    }
}

impl std::error::Error for DeserializationError {}

/// Formats the display message for an [`Error::Redirected`] variant.
fn display_redirected(status: u16, origin: Option<&str>) -> String {
    match origin {
        Some(origin) => format!(
            "server answered with a redirect ({status}) to {origin}; \
             set base_url to the final address"
        ),
        None => format!(
            "server answered with a redirect ({status}) without a location; \
             set base_url to the final address"
        ),
    }
}

/// Formats the display message for an [`Error::Unsupported`] variant.
fn display_unsupported(needs: &str, found: Option<&str>) -> String {
    match found {
        Some(version) => format!("requires {needs}; server version is {version}"),
        None => format!("requires {needs}; could not detect the server version"),
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;
    use std::io;
    use std::time::Duration;

    use super::{
        ApiError, ConfigError, DeserializationError, Error, TimeoutKind, TransportCause,
        transport_cause,
    };

    fn api(status: u16, message: &str) -> Error {
        Error::api(status, message.to_owned())
    }

    fn decode_error(json: &str) -> DeserializationError {
        serde_json::from_str::<Vec<u8>>(json)
            .expect_err("test JSON must fail to decode")
            .into()
    }

    fn http_error() -> Error {
        Error::transport(
            reqwest::Client::new()
                .get("http://user:hunter2@[::1")
                .build()
                .expect_err("an invalid URL is a builder error"),
        )
    }

    /// Every variant that has a cause, built with a distinct cause text.
    fn variants_with_a_cause() -> Vec<Error> {
        vec![
            http_error(),
            Error::Io(io::Error::other("disk-cause")),
            Error::Deserialization {
                endpoint: "GET /api/v3/series/{id}",
                source: decode_error("[1, x]"),
            },
            Error::Config(ConfigError::ReadFile {
                name: "api_key_file",
                path: "/run/secrets/key".into(),
                source: io::Error::other("read-cause"),
            }),
            Error::PartialBulkDelete {
                deleted_ids: vec![1, 2],
                source: Box::new(api(500, "bulk-cause")),
            },
        ]
    }

    #[test]
    fn the_alternate_chain_prints_each_cause_exactly_once() {
        for error in variants_with_a_cause() {
            let mut causes = Vec::new();
            let mut next = error.source();
            while let Some(cause) = next {
                causes.push(cause.to_string());
                next = cause.source();
            }
            assert!(!causes.is_empty(), "{error:?} has no source");
            let chain = format!("{:#}", anyhow::Error::from(error));
            for cause in causes {
                assert_eq!(chain.matches(&cause).count(), 1, "{cause:?} in {chain:?}");
            }
        }
    }

    #[test]
    fn partial_bulk_delete_names_the_ids_and_leaves_the_cause_to_its_source() {
        let error = Error::PartialBulkDelete {
            deleted_ids: vec![1, 2],
            source: Box::new(api(500, "boom")),
        };
        assert_eq!(
            error.to_string(),
            "bulk delete failed after deleting ids [1, 2]"
        );
        assert_eq!(
            format!("{:#}", anyhow::Error::from(error)),
            "bulk delete failed after deleting ids [1, 2]: API error (500): boom"
        );
    }

    #[test]
    fn http_errors_carry_no_url() {
        let error = http_error();
        for rendered in [
            format!("{error:?}"),
            format!("{:#}", anyhow::Error::from(http_error())),
            error.public_message().into_owned(),
        ] {
            assert!(!rendered.contains("hunter2"), "{rendered}");
            assert!(!rendered.contains("::1"), "{rendered}");
        }
    }

    #[test]
    fn decode_errors_keep_the_position_and_category_only() {
        let error = decode_error(r#""sentinel-text""#);
        assert_eq!(
            error.to_string(),
            "the JSON data does not match the expected type at line 1 column 15"
        );
        assert!(!format!("{error:?}").contains("sentinel"));
        assert_eq!(
            decode_error("[1, x]").to_string(),
            "the body is not valid JSON at line 1 column 5"
        );
        assert_eq!(
            decode_error("[1,").to_string(),
            "the JSON ends early at line 1 column 3"
        );
    }

    #[derive(Debug)]
    struct Wrapped(io::Error);

    impl std::fmt::Display for Wrapped {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("client error (Connect)")
        }
    }

    impl std::error::Error for Wrapped {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            Some(&self.0)
        }
    }

    #[test]
    fn transport_cause_names_refused_dns_and_tls_failures() {
        let refused = Wrapped(io::Error::from(io::ErrorKind::ConnectionRefused));
        assert_eq!(transport_cause(&refused), TransportCause::ConnectionRefused);
        let dns = Wrapped(io::Error::other("failed to lookup address information"));
        assert_eq!(transport_cause(&dns), TransportCause::DnsLookup);
        let tls = Wrapped(io::Error::other(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid peer certificate: UnknownIssuer",
        )));
        assert_eq!(transport_cause(&tls), TransportCause::TlsHandshake);
        let other = Wrapped(io::Error::other("connection reset"));
        assert_eq!(transport_cause(&other), TransportCause::Request);
        assert_eq!(TransportCause::DnsLookup.to_string(), "DNS lookup failed");
        assert_eq!(
            TransportCause::TlsHandshake.to_string(),
            "TLS handshake failed"
        );
    }

    #[test]
    fn public_messages_hide_bodies_and_decoder_text() {
        assert_eq!(
            api(500, "stack trace with internals").public_message(),
            "Sonarr API request failed with status 500"
        );
        let deserialization = Error::Deserialization {
            endpoint: "GET /api/v3/series/{id}",
            source: decode_error(r#""sentinel-text""#),
        };
        assert_eq!(
            deserialization.public_message(),
            "Sonarr returned an unexpected response from GET /api/v3/series/{id}"
        );
        let partial = Error::PartialBulkDelete {
            deleted_ids: vec![3],
            source: Box::new(api(500, "body-text")),
        };
        assert_eq!(
            partial.public_message(),
            "bulk delete failed after deleting ids [3]: Sonarr API request failed with status 500"
        );
        assert_eq!(
            Error::Timeout {
                kind: TimeoutKind::Connect
            }
            .public_message(),
            "timed out connecting to Sonarr"
        );
    }

    #[test]
    fn outcome_is_unknown_only_when_sonarr_may_have_acted() {
        let unknown = [
            Error::Timeout {
                kind: TimeoutKind::Request,
            },
            Error::Timeout {
                kind: TimeoutKind::Transfer,
            },
            Error::PartialBulkDelete {
                deleted_ids: vec![1],
                source: Box::new(api(500, "")),
            },
            api(500, ""),
            api(504, ""),
            Error::Deserialization {
                endpoint: "POST /api/v3/command",
                source: decode_error("7"),
            },
        ];
        for error in &unknown {
            assert!(error.outcome_unknown(), "{error:?}");
        }
        let known = [
            Error::Timeout {
                kind: TimeoutKind::Connect,
            },
            http_error(),
            api(400, ""),
            api(499, ""),
            api(401, ""),
            api(403, ""),
            Error::RateLimited {
                retry_after: Duration::from_secs(1),
                response: ApiError::new(429, String::new()),
            },
            Error::MissingApiKey,
        ];
        for error in &known {
            assert!(!error.outcome_unknown(), "{error:?}");
        }
    }

    #[test]
    fn config_errors_never_quote_values() {
        let toml = Error::Config(ConfigError::Toml {
            path: "/etc/sonarr/config.toml".into(),
            line: Some(3),
        });
        assert_eq!(
            toml.to_string(),
            "invalid TOML in /etc/sonarr/config.toml at line 3"
        );
        let unknown = ConfigError::UnknownKey {
            path: "/etc/sonarr/config.toml".into(),
            line: 2,
            message: "unknown field `colour`, expected `level`".to_owned(),
        };
        assert_eq!(
            unknown.to_string(),
            "invalid TOML in /etc/sonarr/config.toml at line 2: unknown field `colour`, expected `level`"
        );
        let extension = ConfigError::InvalidExtension {
            table: "mcp",
            message: Some("unknown field `extra`".to_owned()),
        };
        assert_eq!(
            extension.to_string(),
            "invalid [mcp] table: unknown field `extra`"
        );
        let base_url = ConfigError::InvalidBaseUrl {
            value_kind: "base_url",
            reason: "relative URL without a base".into(),
        };
        assert_eq!(
            base_url.to_string(),
            "base_url is not a usable base URL: relative URL without a base"
        );
    }

    #[test]
    fn command_errors_name_the_command() {
        assert_eq!(
            Error::CommandFailed {
                command_id: crate::models::CommandId::try_from(9).unwrap(),
                message: "indexer down".to_owned()
            }
            .to_string(),
            "command 9 failed: indexer down"
        );
        assert_eq!(
            Error::CommandAborted {
                command_id: crate::models::CommandId::try_from(9).unwrap(),
                status: "aborted".to_owned()
            }
            .to_string(),
            "command 9 ended with status aborted"
        );
        assert_eq!(
            Error::CommandTimedOut {
                command_id: crate::models::CommandId::try_from(9).unwrap(),
                timeout: Duration::from_secs(30)
            }
            .to_string(),
            "command 9 did not finish within 30s"
        );
    }

    #[test]
    fn api_error_extracts_json_message() {
        assert_eq!(
            api(404, r#"{"message":"not found"}"#).to_string(),
            "API error (404): not found"
        );
    }

    #[test]
    fn api_error_extracts_nested_error_message() {
        assert_eq!(
            api(400, r#"{"error":{"message":"bad request"}}"#).to_string(),
            "API error (400): bad request"
        );
    }

    #[test]
    fn api_error_falls_back_to_raw_body() {
        assert_eq!(api(500, "boom").to_string(), "API error (500): boom");
    }

    #[test]
    fn api_error_uses_title_for_404() {
        assert_eq!(
            api(404, r#"{"title":"Not Found","status":404}"#).to_string(),
            "API error (404): Not Found"
        );
    }

    #[test]
    fn api_error_message_wins_over_title_for_404() {
        assert_eq!(
            api(404, r#"{"message":"gone","title":"Not Found"}"#).to_string(),
            "API error (404): gone"
        );
    }

    #[test]
    fn api_error_400_preserves_validation_body() {
        let body = r#"{"title":"One or more validation errors occurred.","errors":{"name":["x"]}}"#;
        assert_eq!(
            api(400, body).to_string(),
            format!("API error (400): {body}")
        );
    }

    #[test]
    fn api_error_empty_body_has_no_trailing_colon() {
        assert_eq!(api(500, "   ").to_string(), "API error (500)");
    }

    #[test]
    fn partial_bulk_delete_is_not_a_not_found_even_when_the_cause_is() {
        let err = Error::PartialBulkDelete {
            deleted_ids: vec![1],
            source: Box::new(api(404, "")),
        };
        assert!(!err.is_not_found());
    }

    #[test]
    fn unsupported_names_the_requirement_and_the_found_version() {
        let err = Error::Unsupported {
            needs: "Sonarr v5",
            found: Some("4.0.15.2941".to_string()),
        };
        assert_eq!(
            err.to_string(),
            "requires Sonarr v5; server version is 4.0.15.2941"
        );
    }

    #[test]
    fn unsupported_without_a_version_says_detection_failed() {
        let err = Error::Unsupported {
            needs: "Sonarr v5",
            found: None,
        };
        assert_eq!(
            err.to_string(),
            "requires Sonarr v5; could not detect the server version"
        );
    }

    #[test]
    fn is_not_found_only_for_404() {
        assert!(api(404, "").is_not_found());
        assert!(!api(500, "").is_not_found());
    }

    #[test]
    fn sonarrs_message_is_every_reason_in_the_body_or_the_whole_body() {
        for (body, said) in [
            (
                r#"{"message": "Too short", "description": "at Foo()"}"#,
                Some("Too short"),
            ),
            (r#"{"detail": "bad detail"}"#, Some("bad detail")),
            (r#"{"error": "bad request"}"#, Some("bad request")),
            (
                r#"[{"errorMessage": "Too short"}, {"errorMessage": "Not a path"}]"#,
                Some("Too short; Not a path"),
            ),
            (
                r#"{"errors": [{"errorMessage": "Too short"}]}"#,
                Some("Too short"),
            ),
            (
                r#"{"title": "Invalid", "errors": {"$.id": ["Not a number"]}}"#,
                Some("Not a number"),
            ),
            (
                r#"{"title": "Invalid", "errors": []}"#,
                Some(r#"{"title": "Invalid", "errors": []}"#),
            ),
            (
                "<html>Bad Gateway</html>\n",
                Some("<html>Bad Gateway</html>"),
            ),
            (
                r#"{"title": "Not Found", "status": 404, "traceId": "00-1"}"#,
                Some("Not Found"),
            ),
            (" \n", None),
            ("", None),
        ] {
            for status in [400, 401, 403, 404, 409, 422, 500, 502] {
                assert_eq!(api(status, body).sonarr_message().as_deref(), said);
            }
        }
    }

    #[test]
    fn every_failure_that_carries_an_answer_shows_it() {
        let answer = |status| ApiError::new(status, r#"{"message": "said"}"#.to_owned());
        for error in [
            api(500, r#"{"message": "said"}"#),
            Error::Authentication(answer(401)),
            Error::Forbidden(answer(403)),
            Error::RateLimited {
                retry_after: Duration::from_secs(1),
                response: answer(429),
            },
            Error::NotFound {
                kind: "Series",
                id: "7".to_owned(),
                response: Some(answer(404)),
            },
            Error::CommandFailed {
                command_id: crate::models::CommandId::try_from(9).unwrap(),
                message: "said".to_owned(),
            },
            Error::PartialBulkDelete {
                deleted_ids: vec![3],
                source: Box::new(api(500, r#"{"message": "said"}"#)),
            },
        ] {
            let public = error.public_message();
            assert!(!public.contains("said"), "{public}");
            assert_eq!(
                error.user_message(),
                format!("{}: said", public.trim_end_matches('.'))
            );
        }
        let silent = Error::NotFound {
            kind: "Series",
            id: "7".to_owned(),
            response: None,
        };
        assert_eq!(silent.user_message(), "Series 7 not found.");
    }
}
