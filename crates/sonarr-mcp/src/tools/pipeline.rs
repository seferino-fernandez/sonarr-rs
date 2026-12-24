//! The checks every tool call passes before it runs, in order: the
//! read-only gate, undeclared argument keys, decoding, then confirmation.
//! Each check runs before anything with an effect, so a malformed call never
//! prompts the user and a refused call never reaches Sonarr.

use rmcp::RoleServer;
use rmcp::model::{CallToolRequestParams, InputRequiredResult};
use rmcp::service::RequestContext;
use serde_json::Value;

use super::arguments::undeclared_key;
use super::catalogue::{Entry, Prepared, ToolFuture};
use super::confirm::{ConfirmationSupport, client_confirmation_support};
use super::handler::AppTools;
use crate::config::ConfirmDestructive;

/// What an admitted tool call does next.
pub(super) enum Admitted<'a> {
    /// Run the call, its arguments decoded once.
    Run(ToolFuture<'a>),
    /// Ask the client to confirm via stateless MRTR first.
    Confirm(InputRequiredResult),
    /// Ask a legacy client to confirm via peer form elicitation, then run.
    ConfirmLegacy(ToolFuture<'a>),
}

/// Whether a call must be confirmed before it runs.
#[derive(Debug, PartialEq, Eq)]
enum Gate {
    Run,
    AskMrtr,
    AskLegacy,
    Refuse,
}

impl AppTools {
    /// Checks `request` for the tool `entry`.
    ///
    /// # Errors
    ///
    /// Returns the tool-error message of the first check that fails.
    pub(super) fn admit(
        &self,
        entry: &Entry,
        request: &CallToolRequestParams,
        context: &RequestContext<RoleServer>,
    ) -> Result<Admitted<'_>, String> {
        if self.settings.read_only && !entry.read_only {
            return Err(format!(
                "read_only: the server runs in read-only mode; tool {} modifies sonarr",
                request.name
            ));
        }
        let arguments = Value::Object(request.arguments.clone().unwrap_or_default());
        if let Some(refusal) = undeclared_key(&arguments, &entry.declared_keys) {
            return Err(refusal);
        }
        let Prepared { run, needs_confirm } = (entry.prepare)(self, arguments.clone())?;
        match gate(
            needs_confirm,
            self.settings.confirm_destructive,
            client_confirmation_support(context),
        ) {
            Gate::Run => {}
            Gate::Refuse => {
                return Err(
                    "confirmation_required: this tool is destructive and this client cannot \
                     confirm it; the server requires confirmation (confirm_destructive = require)"
                        .to_owned(),
                );
            }
            Gate::AskLegacy => return Ok(Admitted::ConfirmLegacy(run)),
            Gate::AskMrtr => match request.request_state.as_deref() {
                None => {
                    return Ok(Admitted::Confirm(
                        self.confirmations.request(request, &arguments)?,
                    ));
                }
                Some(sealed) => self.confirmations.verify(sealed, request, &arguments)?,
            },
        }
        Ok(Admitted::Run(run))
    }
}

fn gate(needs_confirm: bool, policy: ConfirmDestructive, support: ConfirmationSupport) -> Gate {
    if !needs_confirm {
        return Gate::Run;
    }
    match (policy, support) {
        (ConfirmDestructive::Off, _) | (ConfirmDestructive::Auto, ConfirmationSupport::None) => {
            Gate::Run
        }
        (
            ConfirmDestructive::Auto | ConfirmDestructive::Require,
            ConfirmationSupport::StatelessMrtr,
        ) => Gate::AskMrtr,
        (
            ConfirmDestructive::Auto | ConfirmDestructive::Require,
            ConfirmationSupport::LegacyForm,
        ) => Gate::AskLegacy,
        (ConfirmDestructive::Require, ConfirmationSupport::None) => Gate::Refuse,
    }
}

#[cfg(test)]
mod tests {
    use super::{ConfirmationSupport, Gate, gate};
    use crate::config::ConfirmDestructive::{Auto, Off, Require};

    #[test]
    fn only_destructive_tools_are_gated_by_the_policy() {
        let supports = [
            ConfirmationSupport::None,
            ConfirmationSupport::LegacyForm,
            ConfirmationSupport::StatelessMrtr,
        ];
        for policy in [Auto, Require, Off] {
            for support in supports {
                assert_eq!(gate(false, policy, support), Gate::Run);
            }
        }
        assert_eq!(
            gate(true, Auto, ConfirmationSupport::StatelessMrtr),
            Gate::AskMrtr
        );
        assert_eq!(
            gate(true, Auto, ConfirmationSupport::LegacyForm),
            Gate::AskLegacy
        );
        assert_eq!(gate(true, Auto, ConfirmationSupport::None), Gate::Run);
        assert_eq!(
            gate(true, Require, ConfirmationSupport::StatelessMrtr),
            Gate::AskMrtr
        );
        assert_eq!(
            gate(true, Require, ConfirmationSupport::LegacyForm),
            Gate::AskLegacy
        );
        assert_eq!(gate(true, Require, ConfirmationSupport::None), Gate::Refuse);
        assert_eq!(
            gate(true, Off, ConfirmationSupport::StatelessMrtr),
            Gate::Run
        );
        assert_eq!(gate(true, Off, ConfirmationSupport::LegacyForm), Gate::Run);
        assert_eq!(gate(true, Off, ConfirmationSupport::None), Gate::Run);
    }
}
