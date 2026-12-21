//! Destructive-tool confirmation for both modern (2026-07-28+) MRTR clients
//! and legacy (2025-06-18) form-elicitation clients.
//!
//! Modern clients receive a stateless sealed, single-use request state bound
//! to the tool name and a hash of its arguments. Legacy clients receive a
//! peer `elicitation/create` form request with the same timeout.
//!
//! Every failure is a tool-error message the agent can act on, never a
//! protocol error.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use rmcp::RoleServer;
use rmcp::model::{
    CallToolRequestParams, ElicitRequest, ElicitRequestParams, ElicitResult, ElicitationAction,
    ElicitationSchema, InputRequest, InputRequiredResult, ProtocolVersion, RequestStateCodec,
    SealOptions,
};
use rmcp::service::RequestContext;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const CONFIRM_KEY: &str = "confirm";
const SEAL_TTL: Duration = Duration::from_secs(300);
const UNAVAILABLE: &str = "confirmation_unavailable: cannot ask for a confirmation";

/// How many accepted confirmations are remembered; the oldest is forgotten
/// first. A forgotten one can be replayed only until its seal expires.
const CONSUMED_CAPACITY: usize = 4096;

/// The identifier of one confirmation request.
type RequestId = [u8; 16];

/// What a confirmation request seals: its identifier, the tool, and the hash
/// of the arguments it confirms. The tool name is also bound as associated
/// data, so a state never opens for another tool.
#[derive(Serialize, Deserialize)]
struct SealedState {
    id: RequestId,
    tool: String,
    args_sha256: String,
}

/// Seals confirmation requests and remembers the accepted ones.
pub(super) struct Confirmations {
    codec: RequestStateCodec,
    consumed: ConsumedConfirmations,
}

impl Confirmations {
    /// Confirmations sealed with a fresh random key, so a state sealed by
    /// another server process never opens here.
    pub(super) fn new() -> Self {
        let mut key = [0_u8; RequestStateCodec::MIN_KEY_LENGTH];
        let (first, second) = key.split_at_mut(16);
        first.copy_from_slice(Uuid::new_v4().as_bytes());
        second.copy_from_slice(Uuid::new_v4().as_bytes());
        Self {
            codec: RequestStateCodec::new_unchecked(key.to_vec()),
            consumed: ConsumedConfirmations::default(),
        }
    }

    /// Asks the client to confirm running `request`'s tool with `arguments`.
    ///
    /// # Errors
    ///
    /// Returns a tool-error message when the request cannot be built.
    pub(super) fn request(
        &self,
        request: &CallToolRequestParams,
        arguments: &Value,
    ) -> Result<InputRequiredResult, String> {
        let elicitation =
            InputRequest::Elicitation(ElicitRequest::new(form_params(&request.name)?));
        let state = SealedState {
            id: Uuid::new_v4().into_bytes(),
            tool: request.name.to_string(),
            args_sha256: args_sha256(arguments),
        };
        let sealed = self
            .codec
            .seal_json_with(
                &state,
                &SealOptions::new()
                    .ttl(SEAL_TTL)
                    .associated_data(request.name.as_bytes()),
            )
            .map_err(|_error| UNAVAILABLE.to_owned())?;
        let input_requests = BTreeMap::from([(CONFIRM_KEY.to_owned(), elicitation)]);
        Ok(InputRequiredResult::new(Some(input_requests), Some(sealed)))
    }

    /// Checks that `sealed` confirms `request`'s tool with `arguments` and
    /// that the client accepted. An accepted confirmation is spent; a
    /// declined one can be answered again.
    ///
    /// # Errors
    ///
    /// Returns the tool-error message of an invalid, declined or replayed
    /// confirmation.
    pub(super) fn verify(
        &self,
        sealed: &str,
        request: &CallToolRequestParams,
        arguments: &Value,
    ) -> Result<(), String> {
        let state = self
            .codec
            .open_json_with::<SealedState>(sealed, request.name.as_bytes())
            .ok()
            .filter(|state| *state.tool == *request.name)
            .ok_or_else(|| {
                "confirmation_invalid: stale or invalid confirmation state; call the tool again"
                    .to_owned()
            })?;
        if state.args_sha256 != args_sha256(arguments) {
            return Err(
                "confirmation_invalid: arguments changed between confirmation rounds".to_owned(),
            );
        }
        verdict(request).map_err(|reason| format!("confirmation_declined: {reason}"))?;
        if self.consumed.consume(state.id) {
            Ok(())
        } else {
            Err(
                "confirmation_replayed: this confirmation was already used; call the tool again"
                    .to_owned(),
            )
        }
    }
}

/// Builds the form-elicitation parameters asking the user to confirm
/// `tool_name`.
fn form_params(tool_name: &str) -> Result<ElicitRequestParams, String> {
    let requested_schema = ElicitationSchema::builder()
        .required_bool_with(CONFIRM_KEY, |builder| {
            builder
                .title("Confirm destructive operation")
                .description(format!(
                    "Confirm execution of destructive tool '{tool_name}'."
                ))
        })
        .build()
        .map_err(|_error| UNAVAILABLE.to_owned())?;
    Ok(ElicitRequestParams::FormElicitationParams {
        meta: None,
        message: format!("Tool '{tool_name}' is destructive and cannot be undone. Confirm?"),
        requested_schema,
    })
}

/// Validates an [`ElicitResult`] returned by either MRTR or peer elicitation.
fn check_elicitation(elicitation: &ElicitResult) -> Result<(), &'static str> {
    let confirmed = elicitation
        .content
        .as_ref()
        .and_then(|content| content.get(CONFIRM_KEY))
        .and_then(Value::as_bool)
        == Some(true);
    match elicitation.action {
        ElicitationAction::Accept if confirmed => Ok(()),
        ElicitationAction::Accept => Err("the accept response did not confirm the operation"),
        ElicitationAction::Decline => Err("the client declined"),
        ElicitationAction::Cancel => Err("the client cancelled"),
        _ => Err("the client returned an unsupported elicitation action"),
    }
}

/// Whether the client's answer confirms the operation, or why not.
fn verdict(request: &CallToolRequestParams) -> Result<(), &'static str> {
    let response = request
        .input_responses
        .as_ref()
        .and_then(|responses| responses.get(CONFIRM_KEY))
        .cloned()
        .ok_or("missing confirmation response")?;
    let elicitation = serde_json::from_value::<ElicitResult>(response)
        .map_err(|_error| "invalid confirmation response")?;
    check_elicitation(&elicitation)
}

/// Asks a legacy (`2025-06-18`..`< 2026-07-28`) client to confirm running
/// `tool_name` via peer form elicitation.
///
/// # Errors
///
/// Returns a `confirmation_declined:` tool-error message on decline, cancel,
/// timeout, or peer error, or `confirmation_unavailable:` if the form schema
/// cannot be constructed.
pub(super) async fn elicit_legacy(
    tool_name: &str,
    context: &RequestContext<RoleServer>,
) -> Result<(), String> {
    let params = form_params(tool_name)?;
    let result = context
        .peer
        .create_elicitation_with_timeout(params, Some(SEAL_TTL))
        .await
        .map_err(|error| legacy_elicitation_error(&error))?;
    check_elicitation(&result).map_err(|reason| format!("confirmation_declined: {reason}"))
}

fn legacy_elicitation_error(error: &rmcp::ServiceError) -> String {
    match error {
        rmcp::ServiceError::Timeout { .. } => {
            "confirmation_declined: confirmation request timed out".to_owned()
        }
        rmcp::ServiceError::Cancelled { .. } => {
            "confirmation_declined: confirmation request was cancelled".to_owned()
        }
        rmcp::ServiceError::McpError(err) => {
            format!("confirmation_declined: elicitation failed: {}", err.message)
        }
        rmcp::ServiceError::TransportSend(_)
        | rmcp::ServiceError::TransportClosed
        | rmcp::ServiceError::UnexpectedResponse
        | rmcp::ServiceError::SubscriptionLagged { .. }
        | rmcp::ServiceError::InputRequiredRoundsExceeded { .. }
        | rmcp::ServiceError::ListPaginationExceeded { .. }
        | rmcp::ServiceError::ResponseTooLarge { .. } => {
            "confirmation_declined: elicitation request failed".to_owned()
        }
        _ => "confirmation_declined: elicitation request failed".to_owned(),
    }
}

/// The confirmation requests already accepted once, shared by every clone of
/// the handler.
#[derive(Default)]
pub(super) struct ConsumedConfirmations(Mutex<Consumed>);

#[derive(Default)]
struct Consumed {
    ids: HashSet<RequestId>,
    order: VecDeque<RequestId>,
}

impl ConsumedConfirmations {
    /// Spends `id`; false when it was already spent.
    fn consume(&self, id: RequestId) -> bool {
        // A panic while holding the lock leaves the set consistent, so a
        // poisoned lock is still usable.
        let mut consumed = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if !consumed.ids.insert(id) {
            return false;
        }
        consumed.order.push_back(id);
        if consumed.order.len() > CONSUMED_CAPACITY
            && let Some(oldest) = consumed.order.pop_front()
        {
            consumed.ids.remove(&oldest);
        }
        true
    }
}

/// How the client can confirm a destructive tool call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ConfirmationSupport {
    /// Client cannot confirm (older than `2025-06-18` or no form elicitation).
    None,
    /// Legacy (`2025-06-18`..`< 2026-07-28`) client supporting form elicitation
    /// over the peer request channel.
    LegacyForm,
    /// Modern (`2026-07-28+`) client supporting stateless MRTR form elicitation.
    StatelessMrtr,
}

/// How the client in `context` can answer a form elicitation confirmation.
pub(super) fn client_confirmation_support(
    context: &RequestContext<RoleServer>,
) -> ConfirmationSupport {
    let supports_form = context
        .client_capabilities()
        .and_then(|capabilities| capabilities.elicitation)
        .is_some_and(|elicitation| {
            elicitation.form.is_some() || (elicitation.form.is_none() && elicitation.url.is_none())
        });
    if !supports_form {
        return ConfirmationSupport::None;
    }
    match context.protocol_version() {
        Some(version) if version >= ProtocolVersion::V_2026_07_28 => {
            ConfirmationSupport::StatelessMrtr
        }
        Some(version) if version >= ProtocolVersion::V_2025_06_18 => {
            ConfirmationSupport::LegacyForm
        }
        _ => ConfirmationSupport::None,
    }
}

/// The lowercase hex SHA-256 of the canonical JSON of `arguments`. Objects
/// serialize with sorted keys, so the same arguments in another key order
/// hash the same.
fn args_sha256(arguments: &Value) -> String {
    let mut hasher = Sha256::new();
    // Writing to a hasher cannot fail, and a `Value` always serializes.
    drop(serde_json::to_writer(HashWriter(&mut hasher), arguments));
    hasher
        .finalize()
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 0x0f])
        .filter_map(|nibble| char::from_digit(u32::from(nibble), 16))
        .collect()
}

/// Streams serialized bytes into a hasher without buffering them.
struct HashWriter<'a>(&'a mut Sha256);

impl std::io::Write for HashWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.update(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn request(name: &'static str, response: Value) -> CallToolRequestParams {
        CallToolRequestParams::new(name)
            .with_input_responses(BTreeMap::from([(CONFIRM_KEY.to_owned(), response)]))
    }

    fn accept() -> Value {
        json!({"action": "accept", "content": {"confirm": true}})
    }

    fn sealed_for(
        confirmations: &Confirmations,
        request: &CallToolRequestParams,
        arguments: &Value,
    ) -> String {
        confirmations
            .request(request, arguments)
            .expect("confirmation request builds")
            .request_state
            .expect("confirmation state is present")
    }

    #[test]
    fn an_accepted_confirmation_verifies_once() {
        let confirmations = Confirmations::new();
        let request = request("sonarr_delete_series", accept());
        let arguments = json!({"id": 7});
        let sealed = sealed_for(&confirmations, &request, &arguments);

        assert_eq!(confirmations.verify(&sealed, &request, &arguments), Ok(()));
        assert_eq!(
            confirmations.verify(&sealed, &request, &arguments),
            Err(
                "confirmation_replayed: this confirmation was already used; call the tool again"
                    .to_owned()
            )
        );
    }

    #[test]
    fn a_declined_or_unconfirmed_answer_is_declined_and_not_spent() {
        let confirmations = Confirmations::new();
        let arguments = json!({"id": 7});
        for (response, reason) in [
            (json!({"action": "decline"}), "the client declined"),
            (json!({"action": "cancel"}), "the client cancelled"),
            (
                json!({"action": "accept", "content": {"confirm": false}}),
                "did not confirm",
            ),
            (
                json!({"action": "SENTINEL"}),
                "invalid confirmation response",
            ),
        ] {
            let declined = request("sonarr_delete_series", response);
            let sealed = sealed_for(&confirmations, &declined, &arguments);
            let error = confirmations
                .verify(&sealed, &declined, &arguments)
                .expect_err("declined");
            assert!(
                error.starts_with("confirmation_declined:") && error.contains(reason),
                "{error}"
            );
            let accepted = request("sonarr_delete_series", accept());
            assert_eq!(confirmations.verify(&sealed, &accepted, &arguments), Ok(()));
        }
        let missing = CallToolRequestParams::new("sonarr_delete_series");
        let sealed = sealed_for(&confirmations, &missing, &arguments);
        assert_eq!(
            confirmations.verify(&sealed, &missing, &arguments),
            Err("confirmation_declined: missing confirmation response".to_owned())
        );
    }

    #[test]
    fn tampered_sealed_state_is_rejected() {
        let confirmations = Confirmations::new();
        let request = request("sonarr_clear_blocklist", accept());
        let arguments = json!({});
        let mut sealed = sealed_for(&confirmations, &request, &arguments);
        sealed.push('x');

        let error = confirmations
            .verify(&sealed, &request, &arguments)
            .expect_err("tampered state must be rejected");
        assert!(error.starts_with("confirmation_invalid:"), "{error}");
    }

    #[test]
    fn a_state_sealed_by_another_handler_is_rejected() {
        let request = request("sonarr_clear_blocklist", accept());
        let arguments = json!({});
        let sealed = sealed_for(&Confirmations::new(), &request, &arguments);

        let error = Confirmations::new()
            .verify(&sealed, &request, &arguments)
            .expect_err("another key must not open the state");
        assert!(error.starts_with("confirmation_invalid:"), "{error}");
    }

    #[test]
    fn state_sealed_for_a_different_tool_is_rejected() {
        let confirmations = Confirmations::new();
        let arguments = json!({"id": 7});
        let sealed = sealed_for(
            &confirmations,
            &request("sonarr_clear_blocklist", accept()),
            &arguments,
        );

        let error = confirmations
            .verify(
                &sealed,
                &request("sonarr_delete_series", accept()),
                &arguments,
            )
            .expect_err("state must be bound to its tool name");
        assert!(error.starts_with("confirmation_invalid:"), "{error}");
    }

    #[test]
    fn changed_arguments_are_rejected() {
        let confirmations = Confirmations::new();
        let request = request("sonarr_delete_series", accept());
        let sealed = sealed_for(&confirmations, &request, &json!({"id": 7}));

        assert_eq!(
            confirmations.verify(&sealed, &request, &json!({"id": 8})),
            Err("confirmation_invalid: arguments changed between confirmation rounds".to_owned())
        );
    }

    #[test]
    fn the_arguments_hash_is_the_sha256_of_their_canonical_json() {
        let reordered: Value = serde_json::from_str(r#"{"id": 7, "delete_files": true}"#).unwrap();
        assert_eq!(
            args_sha256(&reordered),
            args_sha256(&json!({"delete_files": true, "id": 7}))
        );
        // SHA-256 of `{}`.
        assert_eq!(
            args_sha256(&json!({})),
            "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"
        );
    }

    #[test]
    fn the_sealed_state_holds_the_tool_and_the_arguments_hash() {
        let state = SealedState {
            id: [0; 16],
            tool: "sonarr_delete_series".to_owned(),
            args_sha256: args_sha256(&json!({"id": 7})),
        };
        let encoded = serde_json::to_value(&state).unwrap();
        assert_eq!(encoded["tool"], "sonarr_delete_series");
        assert_eq!(encoded["args_sha256"].as_str().unwrap().len(), 64);
        assert!(!encoded.to_string().contains("\"id\":7"));
    }

    fn id(index: usize) -> RequestId {
        let mut id = [0_u8; 16];
        id[..8].copy_from_slice(&index.to_le_bytes());
        id
    }

    #[test]
    fn the_first_spend_of_an_id_succeeds_and_later_ones_fail() {
        let consumed = ConsumedConfirmations::default();
        assert!(consumed.consume(id(1)));
        assert!(!consumed.consume(id(1)));
        assert!(consumed.consume(id(2)));
    }

    #[test]
    fn the_4097th_distinct_id_evicts_the_oldest() {
        let consumed = ConsumedConfirmations::default();
        for index in 0..=4096 {
            assert!(consumed.consume(id(index)), "{index}");
        }

        assert!(!consumed.consume(id(1)), "the second-oldest is still spent");
        assert!(!consumed.consume(id(4096)), "the newest is still spent");
        assert!(consumed.consume(id(0)), "the oldest was forgotten");
    }
}
