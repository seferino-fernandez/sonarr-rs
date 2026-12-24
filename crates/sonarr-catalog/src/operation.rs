//! The operation trait every catalogue entry implements.

use std::future::Future;

use serde::Serialize;
use sonarr_core::SonarrClient;

use crate::Spec;

/// One Sonarr operation, declared once for every adapter.
pub trait Operation: Sized + 'static {
    /// The typed input [`Operation::call`] takes.
    type Params: Send;
    /// The result, as Sonarr returned it.
    type Output: Serialize + Send;
    /// Names, policy, view and queueing.
    const SPEC: Spec;
    /// The output nests too deeply for a table or CSV, so it is shown only
    /// as JSON.
    const JSON_ONLY: bool = false;

    /// Whether a call with `params` must be confirmed first. Every call of a
    /// destructive operation is, unless the operation overrides this because
    /// some of its calls destroy nothing.
    fn needs_confirmation(_params: &Self::Params) -> bool {
        Self::SPEC.policy.is_destructive()
    }

    /// Runs the operation against Sonarr.
    ///
    /// # Errors
    ///
    /// Returns a [`sonarr_core::Error`] when a client call fails or the
    /// operation refuses its parameters before sending anything.
    fn call(
        client: &SonarrClient,
        params: Self::Params,
    ) -> impl Future<Output = sonarr_core::Result<Self::Output>> + Send;
}
