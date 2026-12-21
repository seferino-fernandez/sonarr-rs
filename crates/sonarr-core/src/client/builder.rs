//! Step-by-step construction of a [`SonarrClient`].

use std::time::Duration;

use secrecy::SecretString;

use super::SonarrClient;
use crate::error::ConfigError;
use crate::transport::{BackendSource, BaseUrl, Limits, Transport};
use crate::{Error, Result};

/// The JSON request limit when none is set.
pub(crate) const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// The download and upload limit when none is set.
pub(crate) const DEFAULT_TRANSFER_TIMEOUT: Duration = Duration::from_secs(300);

/// Builds a [`SonarrClient`]; start from [`SonarrClient::builder`].
///
/// A setting given twice keeps the last value. Errors from
/// [`base_url`](Self::base_url) wait for [`build`](Self::build), so the
/// chain reads straight through.
#[derive(Debug)]
#[must_use = "a builder does nothing until `build` is called"]
pub struct SonarrClientBuilder {
    base_url: Option<Result<BaseUrl>>,
    api_key: Option<SecretString>,
    timeout: Option<Duration>,
    transfer_timeout: Option<Duration>,
    backend: Option<BackendSource>,
}

impl SonarrClientBuilder {
    /// A builder with nothing set.
    pub(super) const fn new() -> Self {
        Self {
            base_url: None,
            api_key: None,
            timeout: None,
            transfer_timeout: None,
            backend: None,
        }
    }
}

/// The base URL of a client built with
/// [`in_memory`](SonarrClientBuilder::in_memory) when none is set.
#[cfg(feature = "test-util")]
const IN_MEMORY_BASE_URL: &str = "http://sonarr.test/";

/// The API key of a client built with
/// [`in_memory`](SonarrClientBuilder::in_memory) when none is set.
#[cfg(feature = "test-util")]
const IN_MEMORY_API_KEY: &str = "in-memory-api-key";

impl SonarrClientBuilder {
    /// The server's base URL, such as `http://localhost:8989` or a
    /// [`BaseUrl`]. Required.
    pub fn base_url<U>(mut self, base_url: U) -> Self
    where
        U: TryInto<BaseUrl>,
        U::Error: Into<Error>,
    {
        self.base_url = Some(base_url.try_into().map_err(Into::into));
        self
    }

    /// The API key sent with every request. Required.
    pub fn api_key(mut self, api_key: SecretString) -> Self {
        self.api_key = Some(api_key);
        self
    }

    /// The limit for a JSON request, from connecting to reading the whole
    /// response. Defaults to 30 seconds.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// The limit for a download or upload, such as a log file or a backup
    /// archive. Defaults to 300 seconds.
    pub fn transfer_timeout(mut self, transfer_timeout: Duration) -> Self {
        self.transfer_timeout = Some(transfer_timeout);
        self
    }

    /// Builds the HTTP client from `http_client` instead of this client's
    /// own settings, such as to set a proxy, TLS roots or a connect timeout.
    ///
    /// [`build`](Self::build) still sets the API key and `User-Agent` as
    /// default headers and turns redirects off, replacing any redirect
    /// policy or default headers set here, so a redirect can never carry
    /// the API key to another host. The request and transfer time limits
    /// still apply to each request.
    pub fn http_client(mut self, http_client: reqwest::ClientBuilder) -> Self {
        self.backend = Some(BackendSource::Http(Box::new(http_client)));
        self
    }

    /// Answers every request from `memory` instead of a server, recording
    /// each one; see [`InMemory`](crate::testing::InMemory). Replaces any
    /// [`http_client`](Self::http_client).
    ///
    /// The base URL defaults to `http://sonarr.test/` and the API key to
    /// `in-memory-api-key`; either may still be set.
    #[cfg(feature = "test-util")]
    pub fn in_memory(mut self, memory: crate::testing::InMemory) -> Self {
        self.backend = Some(BackendSource::InMemory(memory));
        self.base_url
            .get_or_insert_with(|| BaseUrl::try_from(IN_MEMORY_BASE_URL).map_err(Into::into));
        self.api_key
            .get_or_insert_with(|| SecretString::from(IN_MEMORY_API_KEY));
        self
    }

    /// Builds the client, which never follows redirects. Without
    /// [`http_client`](Self::http_client), it also limits connecting to 10
    /// seconds and bypasses any proxy for a `localhost` or loopback base URL.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`] when the base URL is missing or unusable,
    /// the API key is blank or not a valid HTTP header value, or a timeout
    /// is zero; [`Error::MissingApiKey`] when no API key is set; and
    /// [`Error::Http`] when the HTTP client cannot be built.
    pub fn build(self) -> Result<SonarrClient> {
        let base = self.base_url.ok_or(ConfigError::MissingBaseUrl)??;
        let api_key = self.api_key.ok_or(Error::MissingApiKey)?;
        let limits = Limits {
            timeout: positive("timeout", self.timeout.unwrap_or(DEFAULT_TIMEOUT))?,
            transfer_timeout: positive(
                "transfer_timeout",
                self.transfer_timeout.unwrap_or(DEFAULT_TRANSFER_TIMEOUT),
            )?,
        };
        let transport = Transport::new(base, &api_key, limits, self.backend)?;
        Ok(SonarrClient::with_transport(transport))
    }
}

/// Refuses a zero time limit, which would fail every request at once.
fn positive(key: &'static str, limit: Duration) -> Result<Duration> {
    if limit.is_zero() {
        return Err(ConfigError::InvalidValue {
            key,
            reason: "must be greater than zero",
        }
        .into());
    }
    Ok(limit)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use secrecy::SecretString;

    use crate::error::ConfigError;
    use crate::{BaseUrl, Error, SonarrClient};

    fn key() -> SecretString {
        SecretString::from("0123456789abcdef")
    }

    #[test]
    fn a_base_url_and_an_api_key_are_enough() {
        let client = SonarrClient::builder()
            .base_url("http://sonarr.test/prefix")
            .api_key(key())
            .build()
            .unwrap();
        assert!(format!("{client:?}").contains("http://sonarr.test/prefix/"));
    }

    #[test]
    fn a_parsed_base_url_is_accepted() {
        let base: BaseUrl = "http://sonarr.test".parse().unwrap();
        SonarrClient::builder()
            .base_url(base)
            .api_key(key())
            .http_client(reqwest::Client::builder())
            .build()
            .unwrap();
    }

    #[test]
    fn a_missing_base_url_is_a_config_error() {
        let error = SonarrClient::builder().api_key(key()).build().unwrap_err();
        assert!(
            matches!(error, Error::Config(ConfigError::MissingBaseUrl)),
            "{error:?}"
        );
    }

    #[test]
    fn an_unusable_base_url_is_reported_at_build() {
        let error = SonarrClient::builder()
            .base_url("ftp://sonarr.test")
            .api_key(key())
            .build()
            .unwrap_err();
        assert!(
            matches!(
                error,
                Error::Config(ConfigError::InvalidBaseUrl {
                    value_kind: "base_url",
                    ..
                })
            ),
            "{error:?}"
        );
    }

    #[test]
    fn a_missing_api_key_is_missing_api_key() {
        let error = SonarrClient::builder()
            .base_url("http://sonarr.test")
            .build()
            .unwrap_err();
        assert!(matches!(error, Error::MissingApiKey), "{error:?}");
    }

    #[test]
    fn a_blank_api_key_is_refused() {
        let error = SonarrClient::builder()
            .base_url("http://sonarr.test")
            .api_key(SecretString::from("  "))
            .build()
            .unwrap_err();
        assert!(
            matches!(error, Error::Config(ConfigError::BlankApiKey { .. })),
            "{error:?}"
        );
    }

    #[test]
    fn zero_timeouts_are_refused_by_name() {
        for (timeout, transfer, key_name) in [
            (Duration::ZERO, Duration::from_secs(1), "timeout"),
            (Duration::from_secs(1), Duration::ZERO, "transfer_timeout"),
        ] {
            let error = SonarrClient::builder()
                .base_url("http://sonarr.test")
                .api_key(key())
                .timeout(timeout)
                .transfer_timeout(transfer)
                .build()
                .unwrap_err();
            assert!(
                matches!(
                    error,
                    Error::Config(ConfigError::InvalidValue { key, .. }) if key == key_name
                ),
                "{error:?}"
            );
        }
    }
}
