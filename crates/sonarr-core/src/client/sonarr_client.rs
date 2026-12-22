//! The client value every handle borrows, and the request seam under them.

use std::sync::Arc;

use serde::de::{DeserializeOwned, DeserializeSeed};
use tokio::sync::OnceCell;

use super::SonarrClientBuilder;
#[cfg(feature = "config")]
use crate::config::Config;
use crate::redact::Secrets;
use crate::request_spec::{RequestSpec, spec};
use crate::transport::Transport;
use crate::{Error, Result, ServerInfo, models};

/// An authenticated Sonarr client.
///
/// Its state sits behind one `Arc`, so cloning is cheap. Clones share the
/// HTTP connection pool and the [`server_info`](super::System::server_info) cache.
/// Operations are grouped into handles borrowed from the client, such as
/// [`series`](Self::series) and [`commands`](Self::commands); use
/// [`request`](Self::request) for an endpoint without a typed method.
///
/// # Examples
///
/// ```no_run
/// use std::time::Duration;
///
/// use sonarr_core::models::SeriesId;
/// use sonarr_core::{SecretString, SonarrClient};
///
/// # async fn run() -> Result<(), sonarr_core::Error> {
/// let client = SonarrClient::builder()
///     .base_url("http://localhost:8989")
///     .api_key(SecretString::from("0123456789abcdef0123456789abcdef"))
///     .timeout(Duration::from_secs(10))
///     .build()?;
/// let series = client.series().get(SeriesId::try_from(1)?).await?;
/// # Ok(())
/// # }
/// ```
///
/// A handle does nothing until one of its methods is awaited, so an unused
/// handle is a mistake:
///
/// ```compile_fail
/// #![deny(unused_must_use)]
/// # fn run(client: sonarr_core::SonarrClient) {
/// client.series();
/// # }
/// ```
#[derive(Clone)]
pub struct SonarrClient {
    inner: Arc<Inner>,
}

/// The state every clone of a [`SonarrClient`] shares.
struct Inner {
    /// Sends every request.
    transport: Transport,
    /// Detected server info, filled by the first successful
    /// [`server_info`](SonarrClient::server_info) call.
    server_info: OnceCell<ServerInfo>,
}

/// Why [`SonarrClient::detect_server_info`] produced no cacheable result.
enum Undetected {
    /// A 401 or 429, which `server_info` propagates.
    Fatal(Error),
    /// `GET /api` failed some other way. The caller still gets this info,
    /// but it is not cached, so the next call retries.
    Degraded(ServerInfo),
}

impl std::fmt::Debug for SonarrClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Deliberately avoid printing the HTTP client's default headers:
        // they hold the API key.
        f.debug_struct("SonarrClient")
            .field("base_url", &self.inner.transport.base_url().as_str())
            .finish_non_exhaustive()
    }
}

impl SonarrClient {
    /// A builder for a client; [`base_url`](SonarrClientBuilder::base_url)
    /// and [`api_key`](SonarrClientBuilder::api_key) are required.
    pub fn builder() -> SonarrClientBuilder {
        SonarrClientBuilder::new()
    }

    /// Builds an authenticated client from [`Config`].
    ///
    /// A JSON request is limited to `config.timeout`; downloads and uploads
    /// to `config.transfer_timeout`; connecting to 10 seconds. A `localhost`
    /// or loopback `base_url` bypasses any proxy set in the environment.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`] when the API key is blank or not a valid
    /// HTTP header value, or a timeout is zero. Returns [`Error::Http`] when
    /// the HTTP client cannot be constructed.
    #[cfg(feature = "config")]
    pub fn from_config(config: &Config) -> Result<Self> {
        Self::builder()
            .base_url(config.base_url.clone())
            .api_key(config.api_key.clone())
            .timeout(config.timeout)
            .transfer_timeout(config.transfer_timeout)
            .build()
    }

    /// Wraps `transport` as a new client with nothing detected yet.
    pub(super) fn with_transport(transport: Transport) -> Self {
        Self {
            inner: Arc::new(Inner {
                transport,
                server_info: OnceCell::new(),
            }),
        }
    }

    /// The literal secrets this client knows, its API key among them, for
    /// building presentable output with
    /// [`Redacted::new`](crate::redact::Redacted::new).
    #[must_use]
    pub fn secrets(&self) -> &Secrets {
        self.inner.transport.secrets()
    }

    /// The transport every request goes through.
    pub(crate) fn transport(&self) -> &Transport {
        &self.inner.transport
    }

    /// The request seam: sends `spec` and returns its response when the
    /// status is 2xx.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub(crate) async fn send(&self, spec: RequestSpec) -> Result<crate::transport::Response> {
        self.inner.transport.send(spec).await
    }

    /// [`send`](Self::send), decoding the response body as `T`; a decode
    /// failure names `spec`'s route label.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub(crate) async fn call<T: DeserializeOwned>(&self, spec: RequestSpec) -> Result<T> {
        let route = spec.route;
        self.send(spec).await?.json(route).await
    }

    /// [`call`](Self::call), decoding the response body with `seed`.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub(crate) async fn call_seed<S, T>(&self, spec: RequestSpec, seed: S) -> Result<T>
    where
        S: for<'de> DeserializeSeed<'de, Value = T>,
    {
        let route = spec.route;
        self.send(spec).await?.json_seed(route, seed).await
    }

    /// The server's application version and API versions, detected once per
    /// client and shared by its clones.
    ///
    /// Reads `GET /api`, taking `app_version` from its `X-Application-Version`
    /// header. When that header is absent, or `GET /api` fails with anything
    /// not listed under Errors, `app_version` falls back to `system/status`'s
    /// `version`, and is `None` if that fails too. Such a `GET /api` failure
    /// still returns `Ok`, with `api_current: None` and no deprecated
    /// versions; that result is not cached, so the next call retries.
    /// Concurrent first calls share one detection, and errors are never
    /// cached.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Authentication`] when Sonarr rejects the API key, and
    /// [`Error::RateLimited`] when Sonarr responds with HTTP 429.
    pub(crate) async fn server_info(&self) -> Result<ServerInfo> {
        match self
            .inner
            .server_info
            .get_or_try_init(|| self.detect_server_info())
            .await
        {
            Ok(info) => Ok(info.clone()),
            Err(Undetected::Degraded(info)) => Ok(info),
            Err(Undetected::Fatal(error)) => Err(error),
        }
    }

    /// Runs one uncached detection for [`server_info`](Self::server_info).
    async fn detect_server_info(&self) -> std::result::Result<ServerInfo, Undetected> {
        match self.api_root().await {
            Ok((info, header_version)) => {
                let app_version = match header_version {
                    Some(version) => Some(version),
                    None => self.status_version().await,
                };
                Ok(ServerInfo {
                    app_version,
                    api_current: info.current,
                    api_deprecated: info.deprecated.unwrap_or_default(),
                })
            }
            Err(error @ (Error::Authentication | Error::RateLimited { .. })) => {
                Err(Undetected::Fatal(error))
            }
            Err(_) => Err(Undetected::Degraded(ServerInfo {
                app_version: self.status_version().await,
                api_current: None,
                api_deprecated: Vec::new(),
            })),
        }
    }

    /// `system/status`'s `version`, or `None` when it is absent or the
    /// request fails for any reason.
    async fn status_version(&self) -> Option<String> {
        self.system()
            .status()
            .await
            .ok()
            .and_then(|status| status.version)
    }

    /// `GET /api`, returning the decoded body and the non-empty
    /// `X-Application-Version` response header.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub(super) async fn api_root(&self) -> Result<(models::ApiInfoResource, Option<String>)> {
        let spec = spec!(GET Root);
        let route = spec.route;
        let response = self.send(spec).await?;
        let app_version = response
            .headers()
            .get("X-Application-Version")
            .and_then(|value| value.to_str().ok())
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        let info = response.json(route).await?;
        Ok((info, app_version))
    }

    /// Refuses a server older than Sonarr v5, detecting its version through
    /// the cached [`server_info`](Self::server_info).
    ///
    /// # Errors
    ///
    /// Returns [`Error::Unsupported`] when the server is older than v5, and
    /// any error [`server_info`](Self::server_info) returns.
    #[cfg(feature = "v5")]
    pub(super) async fn require_v5(&self) -> Result<()> {
        require_v5_server(self.server_info().await?)
    }
}

/// Accepts `info` when it describes a Sonarr v5 or newer server.
///
/// The server is v5 when `app_version`'s leading integer (the digits before
/// the first `.`) is at least 5. When `app_version` is `None` or has no such
/// integer, the server is v5 when `api_current` is `v<N>` with `N` at least 5.
///
/// # Errors
///
/// Returns [`Error::Unsupported`] naming `app_version`, or else
/// `api_current`, when the server is not v5.
#[cfg(feature = "v5")]
fn require_v5_server(info: ServerInfo) -> Result<()> {
    let app_major = info
        .app_version
        .as_deref()
        .and_then(|version| version.split('.').next())
        .and_then(|major| major.parse::<u32>().ok());
    let is_v5 = match app_major {
        Some(major) => major >= 5,
        None => info
            .api_current
            .as_deref()
            .and_then(|current| current.strip_prefix('v'))
            .and_then(|major| major.parse::<u32>().ok())
            .is_some_and(|major| major >= 5),
    };
    if is_v5 {
        Ok(())
    } else {
        Err(Error::Unsupported {
            needs: "Sonarr v5",
            found: info.app_version.or(info.api_current),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::SonarrClient;
    use crate::SecretString;

    #[cfg(feature = "v5")]
    fn info(app_version: Option<&str>, api_current: Option<&str>) -> crate::ServerInfo {
        crate::ServerInfo {
            app_version: app_version.map(str::to_owned),
            api_current: api_current.map(str::to_owned),
            api_deprecated: Vec::new(),
        }
    }

    #[cfg(feature = "v5")]
    #[test]
    fn a_v4_app_version_is_unsupported() {
        let error = super::require_v5_server(info(Some("4.0.15.2941"), Some("v3"))).unwrap_err();
        assert!(
            matches!(
                &error,
                crate::Error::Unsupported { needs: "Sonarr v5", found: Some(found) }
                    if found == "4.0.15.2941"
            ),
            "{error:?}"
        );
    }

    #[cfg(feature = "v5")]
    #[test]
    fn a_v4_app_version_wins_over_a_v5_api_current() {
        let error = super::require_v5_server(info(Some("4.0.15.2941"), Some("v5"))).unwrap_err();
        assert!(
            matches!(&error, crate::Error::Unsupported { .. }),
            "{error:?}"
        );
    }

    #[cfg(feature = "v5")]
    #[test]
    fn a_v5_app_version_is_supported() {
        super::require_v5_server(info(Some("5.0.0.123"), Some("v3"))).unwrap();
    }

    #[cfg(feature = "v5")]
    #[test]
    fn without_an_app_version_a_v5_api_current_is_supported() {
        super::require_v5_server(info(None, Some("v5"))).unwrap();
    }

    #[cfg(feature = "v5")]
    #[test]
    fn an_unparsable_app_version_falls_back_to_api_current() {
        super::require_v5_server(info(Some("develop"), Some("v5"))).unwrap();
        let error = super::require_v5_server(info(Some("develop"), Some("v3"))).unwrap_err();
        assert!(
            matches!(
                &error,
                crate::Error::Unsupported { found: Some(found), .. } if found == "develop"
            ),
            "{error:?}"
        );
    }

    #[cfg(feature = "v5")]
    #[test]
    fn without_an_app_version_a_v3_api_current_is_unsupported_and_named() {
        let error = super::require_v5_server(info(None, Some("v3"))).unwrap_err();
        assert!(
            matches!(
                &error,
                crate::Error::Unsupported { found: Some(found), .. } if found == "v3"
            ),
            "{error:?}"
        );
    }

    #[cfg(feature = "v5")]
    #[test]
    fn with_no_version_at_all_the_server_is_unsupported_without_a_found_version() {
        let error = super::require_v5_server(info(None, None)).unwrap_err();
        assert!(
            matches!(
                &error,
                crate::Error::Unsupported {
                    needs: "Sonarr v5",
                    found: None
                }
            ),
            "{error:?}"
        );
    }

    #[test]
    fn client_debug_omits_api_key() {
        let key = "k".repeat(32);
        let client = SonarrClient::builder()
            .base_url("http://sonarr.test:8989")
            .api_key(SecretString::from(key.as_str()))
            .build()
            .expect("client builds");
        let rendered = format!("{client:?}");
        assert!(!rendered.contains(&key), "{rendered}");
        assert!(rendered.contains("http://sonarr.test:8989"), "{rendered}");
    }
}
