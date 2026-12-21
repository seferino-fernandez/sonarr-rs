//! Provides environment-variable sources for [`crate::Config`].
//!
//! Splitting the "where does an env var come from?" question behind a trait
//! lets production code read from the process environment while tests pass
//! an in-memory [`MapEnv`]. The config module never calls
//! `std::env::var` directly; every env read goes through an
//! [`Env`] implementation.
//!
//! Two small helpers, [`env_non_empty`] and
//! [`env_non_empty_u64`], treat empty strings as
//! "unset" and parse `u64` values, matching how every `SONARR_*` variable
//! except `SONARR_API_KEY` is interpreted across the workspace. That one is
//! read raw, so a set but empty key is an error rather than unset.
//!
//! # Example
//!
//! ```
//! use sonarr_core::env::{MapEnv, env_non_empty, env_non_empty_u64};
//!
//! let env = MapEnv::new()
//!     .with("SONARR_BASE_URL", "https://sonarr.example.test")
//!     .with("SONARR_HTTP_TIMEOUT_SECS", "45");
//!
//! assert_eq!(
//!     env_non_empty(&env, "SONARR_BASE_URL").as_deref(),
//!     Some("https://sonarr.example.test")
//! );
//! assert_eq!(
//!     env_non_empty_u64(&env, "SONARR_HTTP_TIMEOUT_SECS")?,
//!     Some(45)
//! );
//! # Ok::<(), sonarr_core::error::ConfigError>(())
//! ```

use std::collections::HashMap;

use crate::error::ConfigError;

/// Source of configuration environment variables.
///
/// The production impl ([`SystemEnv`]) reads from the real process
/// environment. Test fakes ([`MapEnv`]) hold an in-memory map.
pub trait Env {
    /// Returns the raw value for `key`, or `None` if unset.
    ///
    /// Mirrors `std::env::var(key).ok()`: empty strings round-trip as
    /// `Some("")`. Call sites that want to treat empty as missing should
    /// layer [`env_non_empty`] on top.
    fn get(&self, key: &str) -> Option<String>;
}

/// Production [`Env`] backed by `std::env::var`. Zero state.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemEnv;

impl Env for SystemEnv {
    fn get(&self, key: &str) -> Option<String> {
        std::env::var(key).ok()
    }
}

/// In-memory [`Env`] for tests. Keys absent from the map return `None`;
/// empty-string values round-trip as `Some("")` to match [`SystemEnv`].
///
/// Construct with [`MapEnv::new`] (empty) or [`MapEnv::default`], then
/// chain [`MapEnv::with`] to insert keys.
#[derive(Debug, Default, Clone)]
pub struct MapEnv {
    vars: HashMap<String, String>,
}

impl MapEnv {
    /// Returns a new empty `MapEnv`. Equivalent to [`MapEnv::default`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts `key` and `value`, returning `self` so calls can be chained.
    #[must_use]
    pub fn with<K, V>(mut self, key: K, value: V) -> Self
    where
        K: Into<String>,
        V: Into<String>,
    {
        self.vars.insert(key.into(), value.into());
        self
    }
}

impl Env for MapEnv {
    fn get(&self, key: &str) -> Option<String> {
        self.vars.get(key).cloned()
    }
}

/// Returns the value of `key` from `env` if it is set and non-empty.
///
/// Treats empty strings as "unset" so a `FOO=` line in a `.env` file or a
/// cleared-but-not-unset shell variable does not clobber a value coming from
/// TOML or defaults.
pub fn env_non_empty(env: &impl Env, key: &str) -> Option<String> {
    env.get(key).filter(|value| !value.is_empty())
}

/// Returns the value of `key` from `env` parsed as `u64`, if set and non-empty.
///
/// Builds on [`env_non_empty`]: unset or empty values return `Ok(None)`,
/// leaving the caller's current value untouched.
///
/// # Errors
///
/// Returns [`ConfigError::InvalidEnv`] naming `key`, but not its value, when
/// the value is not a whole number.
pub fn env_non_empty_u64(env: &impl Env, key: &'static str) -> Result<Option<u64>, ConfigError> {
    env_non_empty(env, key)
        .map(|value| {
            value.parse().map_err(|_invalid| ConfigError::InvalidEnv {
                var: key,
                reason: "expected a whole number",
            })
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_u64_names_the_variable_but_not_the_value() {
        let env = MapEnv::new().with("SONARR_HTTP_TIMEOUT_SECS", "abc");
        let error = env_non_empty_u64(&env, "SONARR_HTTP_TIMEOUT_SECS").unwrap_err();
        assert!(
            matches!(
                error,
                ConfigError::InvalidEnv {
                    var: "SONARR_HTTP_TIMEOUT_SECS",
                    ..
                }
            ),
            "{error:?}"
        );
        assert!(!format!("{error} {error:?}").contains("abc"));
    }

    #[test]
    fn unset_and_empty_u64_are_none() {
        let env = MapEnv::new().with("EMPTY", "");
        assert_eq!(env_non_empty_u64(&env, "EMPTY").unwrap(), None);
        assert_eq!(env_non_empty_u64(&env, "UNSET").unwrap(), None);
    }
}
