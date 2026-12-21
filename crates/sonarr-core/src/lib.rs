#![doc = include_str!("../README.md")]

/// The authenticated Sonarr client and its resource handles.
pub mod client;
/// Configuration loading.
#[cfg(feature = "config")]
pub mod config;
/// Environment-variable source abstraction (testable).
#[cfg(feature = "config")]
pub mod env;
/// Error types.
pub mod error;
/// Request/response schemas for the Sonarr API.
pub mod models;
pub mod prelude;
/// Redaction of credentials from presented output.
pub mod redact;
mod request_spec;
/// Validated request types.
pub mod requests;
mod server_info;
/// An in-memory transport and error builders for tests; not covered by
/// semver.
#[cfg(feature = "test-util")]
pub mod testing;
mod transport;

pub use client::{SonarrClient, SonarrClientBuilder};
#[cfg(feature = "config")]
pub use config::{Config, ConfigOverrides};
pub use error::{Error, Result};
/// The HTTP method a raw [`SonarrClient::request`] sends, re-exported from
/// `reqwest`.
pub use reqwest::Method;
pub use secrecy::{ExposeSecret, SecretString};
pub use server_info::ServerInfo;
pub use transport::BaseUrl;
