//! The operation trait every catalogue entry implements.

use std::future::Future;

use serde::Serialize;
use sonarr_core::SonarrClient;
use sonarr_core::redact::Redacted;

use crate::Spec;

/// Why an operation produced no output.
#[derive(Debug)]
pub enum Failure {
    /// The client call failed.
    Core(sonarr_core::Error),
    /// The result could not be serialized for redaction.
    Serialize(serde_json::Error),
}

impl From<sonarr_core::Error> for Failure {
    fn from(error: sonarr_core::Error) -> Self {
        Self::Core(error)
    }
}

impl From<serde_json::Error> for Failure {
    fn from(error: serde_json::Error) -> Self {
        Self::Serialize(error)
    }
}

/// One Sonarr operation, declared once for every adapter.
pub trait Operation: Sized + 'static {
    /// The typed input [`Operation::call`] takes.
    type Params: Send;
    /// The result, before redaction.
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

    /// Runs the operation and redacts its result with the client's secrets.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Core`] when the call fails and
    /// [`Failure::Serialize`] when the result cannot be serialized.
    fn handle(
        client: &SonarrClient,
        params: Self::Params,
    ) -> impl Future<Output = Result<Redacted<Self::Output>, Failure>> + Send {
        async move {
            let output = Self::call(client, params).await?;
            Ok(Redacted::new(&output, client.secrets())?)
        }
    }
}
