#![doc = include_str!("../README.md")]

pub mod client;
#[cfg(feature = "config")]
pub mod config;
#[cfg(feature = "config")]
pub mod env;
pub mod error;
pub mod models;
pub mod prelude;
pub mod redact;
mod request_spec;
pub mod requests;
mod server_info;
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
