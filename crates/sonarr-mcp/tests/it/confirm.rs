//! Destructive tools under each confirmation policy, for clients that can
//! and cannot confirm, answering accept, decline or replaying an accepted
//! confirmation.

use serde_json::{Value, json};
use sonarr_core::Method;
use sonarr_mcp::ConfirmDestructive;

use crate::common::memory;
use crate::common::{Client, LegacyMcp, LegacyReply, Mcp, SENTINEL, accept, confirming, decline};

/// The destructive tool every case calls, its arguments and the request
/// it sends when it runs.
const TOOL: &str = "sonarr_delete_series";
const SENT: &str = "DELETE /api/v3/series/7";

/// The arguments every case calls [`TOOL`] with.
fn arguments() -> Value {
    json!({"id": 7})
}

/// How a client answers a confirmation request.
#[derive(Clone, Copy, Debug)]
enum Answer {
    Accept,
    Decline,
    /// Accepts, then sends the same accepted retry again.
    Replay,
}

/// What a case does.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    /// Runs without asking.
    Runs,
    /// Refused without asking, with this error prefix.
    Refused(&'static str),
    /// Asks; then the answer runs it or is refused with this error prefix.
    Asks(Result<(), &'static str>),
}

/// What `policy` does for `client` answering `answer`.
fn expected(policy: ConfirmDestructive, client: Client, answer: Answer) -> Outcome {
    match (policy, client, answer) {
        (ConfirmDestructive::Require, Client::Plain, _) => {
            Outcome::Refused("confirmation_required:")
        }
        (
            ConfirmDestructive::Auto | ConfirmDestructive::Require,
            Client::Eliciting,
            Answer::Accept,
        ) => Outcome::Asks(Ok(())),
        (
            ConfirmDestructive::Auto | ConfirmDestructive::Require,
            Client::Eliciting,
            Answer::Decline,
        ) => Outcome::Asks(Err("confirmation_declined:")),
        (
            ConfirmDestructive::Auto | ConfirmDestructive::Require,
            Client::Eliciting,
            Answer::Replay,
        ) => Outcome::Asks(Err("confirmation_replayed:")),
        _ => Outcome::Runs,
    }
}

/// Runs one case and returns what happened and the requests it sent.
async fn case(
    policy: ConfirmDestructive,
    client: Client,
    answer: Answer,
) -> (Outcome, Vec<String>) {
    let upstream = memory();
    upstream.respond(Method::DELETE, "/api/v3/series/{id}", 200, json!({}));
    let mut mcp = Mcp::open(&upstream, confirming(policy), client);
    let first = mcp.call(TOOL, arguments()).await;
    if !first.is_complete() {
        let state = first.request_state().to_owned();
        assert_eq!(mcp.sent(), Vec::<String>::new(), "asking sends nothing");
        let reply = match answer {
            Answer::Decline => decline(),
            Answer::Accept | Answer::Replay => accept(),
        };
        let mut answered = mcp.answer(TOOL, arguments(), &state, reply.clone()).await;
        if matches!(answer, Answer::Replay) {
            answered.assert_ok();
            answered = mcp.answer(TOOL, arguments(), &state, reply).await;
        }
        let outcome = if answered.is_error() {
            let text = answered.error_text();
            let prefix = text.split_inclusive(':').next().unwrap_or(text);
            Outcome::Asks(Err(known_prefix(prefix)))
        } else {
            Outcome::Asks(Ok(()))
        };
        return (outcome, mcp.sent());
    }
    let outcome = if first.is_error() {
        let text = first.error_text();
        Outcome::Refused(known_prefix(
            text.split_inclusive(':').next().unwrap_or(text),
        ))
    } else {
        Outcome::Runs
    };
    (outcome, mcp.sent())
}

/// `prefix` as one of the error prefixes [`expected`] names, so outcomes
/// compare by value.
fn known_prefix(prefix: &str) -> &'static str {
    [
        "confirmation_required:",
        "confirmation_declined:",
        "confirmation_replayed:",
        "confirmation_invalid:",
    ]
    .into_iter()
    .find(|known| *known == prefix)
    .unwrap_or("unexpected error")
}

#[tokio::test]
async fn every_policy_client_and_answer_does_what_the_policy_says() {
    for policy in [
        ConfirmDestructive::Auto,
        ConfirmDestructive::Require,
        ConfirmDestructive::Off,
    ] {
        for client in Client::ALL {
            for answer in [Answer::Accept, Answer::Decline, Answer::Replay] {
                let expected = expected(policy, client, answer);
                let ran = matches!(expected, Outcome::Runs | Outcome::Asks(Ok(())))
                    || matches!(answer, Answer::Replay)
                        && matches!(expected, Outcome::Asks(Err(_)));
                let (outcome, sent) = case(policy, client, answer).await;
                let label = format!("{policy:?} {client:?} {answer:?}");
                assert_eq!(outcome, expected, "{label}");
                let want: Vec<String> =
                    std::iter::repeat_n(SENT.to_owned(), usize::from(ran)).collect();
                assert_eq!(sent, want, "{label}");
            }
        }
    }
}

#[tokio::test]
async fn a_declined_confirmation_can_be_accepted_afterwards() {
    let upstream = memory();
    upstream.respond(Method::POST, "/api/v3/system/restart", 200, json!({}));
    let mut mcp = Mcp::over(&upstream);
    let name = "sonarr_restart_system";
    let state = mcp.call(name, json!({})).await.request_state().to_owned();

    let declined = mcp.answer(name, json!({}), &state, decline()).await;
    assert!(
        declined.error_text().starts_with("confirmation_declined:"),
        "{declined:?}"
    );
    assert_eq!(mcp.sent(), Vec::<String>::new());

    mcp.answer(name, json!({}), &state, accept())
        .await
        .assert_ok();
    assert_eq!(mcp.sent(), ["POST /api/v3/system/restart"]);
}

#[tokio::test]
async fn a_forged_mismatched_or_garbled_confirmation_is_refused() {
    let mut mcp = Mcp::over(&memory());
    let sealed = mcp.call(TOOL, arguments()).await.request_state().to_owned();
    for (state, retried, answer, prefix) in [
        (
            "invalid-state",
            arguments(),
            accept(),
            "confirmation_invalid:",
        ),
        (
            sealed.as_str(),
            json!({"id": 8}),
            accept(),
            "confirmation_invalid:",
        ),
        (
            sealed.as_str(),
            arguments(),
            json!({"action": SENTINEL}),
            "confirmation_declined:",
        ),
    ] {
        let call = mcp.answer(TOOL, retried, state, answer).await;
        assert!(call.error_text().starts_with(prefix), "{call:?}");
    }
    assert_eq!(mcp.sent(), Vec::<String>::new());
}

#[tokio::test]
async fn legacy_eliciting_client_confirms_and_runs_on_accept() {
    for version in ["2025-06-18", "2025-11-25"] {
        for capabilities in [
            json!({"elicitation": {"form": {}}}),
            json!({"elicitation": {}}),
        ] {
            let upstream = memory();
            upstream.respond(Method::DELETE, "/api/v3/series/{id}", 200, json!({}));
            let mut mcp = LegacyMcp::open(
                &upstream,
                confirming(ConfirmDestructive::Auto),
                version,
                capabilities.clone(),
            )
            .await;

            let (call, elicited) = mcp
                .call(TOOL, arguments(), LegacyReply::Result(accept()))
                .await;
            call.assert_ok();
            let params = elicited.expect("legacy client must receive elicitation/create");
            assert_eq!(params["mode"], "form", "{version} {capabilities}");
            assert!(
                params["message"]
                    .as_str()
                    .is_some_and(|msg| msg.contains(TOOL)),
                "{params}"
            );
            assert_eq!(mcp.sent(), [SENT], "{version} {capabilities}");
        }
    }
}

#[tokio::test]
async fn legacy_decline_cancel_unconfirmed_and_error_refuse_without_sending() {
    for (reply, expected_substring) in [
        (LegacyReply::Result(decline()), "the client declined"),
        (
            LegacyReply::Result(json!({"action": "cancel"})),
            "the client cancelled",
        ),
        (
            LegacyReply::Result(json!({"action": "accept", "content": {"confirm": false}})),
            "did not confirm",
        ),
        (
            LegacyReply::Error {
                code: -32601,
                message: "elicitation unsupported",
            },
            "elicitation failed: elicitation unsupported",
        ),
    ] {
        let upstream = memory();
        upstream.respond(Method::DELETE, "/api/v3/series/{id}", 200, json!({}));
        let mut mcp = LegacyMcp::open(
            &upstream,
            confirming(ConfirmDestructive::Require),
            "2025-06-18",
            json!({"elicitation": {"form": {}}}),
        )
        .await;

        let (call, elicited) = mcp.call(TOOL, arguments(), reply).await;
        assert!(elicited.is_some(), "should have elicited");
        let text = call.error_text();
        assert!(
            text.starts_with("confirmation_declined:") && text.contains(expected_substring),
            "{text}"
        );
        assert_eq!(mcp.sent(), Vec::<String>::new());
    }
}

#[tokio::test]
async fn accepting_the_prompt_of_a_cancelled_call_does_not_run_it() {
    let upstream = memory();
    upstream.respond(Method::DELETE, "/api/v3/series/{id}", 200, json!({}));
    upstream.respond(Method::GET, "/api/v3/tag", 200, json!([]));
    let mut mcp = LegacyMcp::open(
        &upstream,
        confirming(ConfirmDestructive::Auto),
        "2025-06-18",
        json!({"elicitation": {"form": {}}}),
    )
    .await;

    mcp.cancel_then_answer(TOOL, arguments(), accept()).await;
    // Later calls are answered after the accept was read, so a tool that
    // still ran would have sent its request by then.
    for _ in 0..3 {
        let (call, _) = mcp
            .call("sonarr_list_tags", json!({}), LegacyReply::Timeout)
            .await;
        call.assert_ok();
    }
    assert_eq!(mcp.sent(), ["GET /api/v3/tag"; 3]);
}

#[tokio::test(start_paused = true)]
async fn legacy_elicitation_timeout_returns_declined_error() {
    let upstream = memory();
    upstream.respond(Method::DELETE, "/api/v3/series/{id}", 200, json!({}));
    let mut mcp = LegacyMcp::open(
        &upstream,
        confirming(ConfirmDestructive::Auto),
        "2025-06-18",
        json!({"elicitation": {"form": {}}}),
    )
    .await;

    let (call, elicited) = mcp.call(TOOL, arguments(), LegacyReply::Timeout).await;
    assert!(elicited.is_some(), "should have elicited");
    let text = call.error_text();
    assert!(
        text.starts_with("confirmation_declined:") && text.contains("timed out"),
        "{text}"
    );
    assert_eq!(mcp.sent(), Vec::<String>::new());
}

struct LegacyCase {
    version: &'static str,
    capabilities: Value,
    policy: ConfirmDestructive,
    should_elicit: bool,
    should_run: bool,
    error_prefix: Option<&'static str>,
}

fn legacy_case(
    version: &'static str,
    capabilities: Value,
    policy: ConfirmDestructive,
    outcome: (bool, bool, Option<&'static str>),
) -> LegacyCase {
    LegacyCase {
        version,
        capabilities,
        policy,
        should_elicit: outcome.0,
        should_run: outcome.1,
        error_prefix: outcome.2,
    }
}

fn legacy_cases() -> Vec<LegacyCase> {
    let form = json!({"elicitation": {"form": {}}});
    let plain = json!({});
    let url_only = json!({"elicitation": {"url": {}}});
    vec![
        legacy_case(
            "2025-06-18",
            form.clone(),
            ConfirmDestructive::Auto,
            (true, true, None),
        ),
        legacy_case(
            "2025-06-18",
            form.clone(),
            ConfirmDestructive::Require,
            (true, true, None),
        ),
        legacy_case(
            "2025-06-18",
            form.clone(),
            ConfirmDestructive::Off,
            (false, true, None),
        ),
        legacy_case(
            "2025-06-18",
            plain.clone(),
            ConfirmDestructive::Auto,
            (false, true, None),
        ),
        legacy_case(
            "2025-06-18",
            plain.clone(),
            ConfirmDestructive::Require,
            (false, false, Some("confirmation_required:")),
        ),
        legacy_case(
            "2025-06-18",
            url_only,
            ConfirmDestructive::Require,
            (false, false, Some("confirmation_required:")),
        ),
        legacy_case(
            "2025-06-18",
            plain,
            ConfirmDestructive::Off,
            (false, true, None),
        ),
        legacy_case(
            "2024-11-05",
            form.clone(),
            ConfirmDestructive::Auto,
            (false, true, None),
        ),
        legacy_case(
            "2024-11-05",
            form.clone(),
            ConfirmDestructive::Require,
            (false, false, Some("confirmation_required:")),
        ),
        legacy_case(
            "2024-11-05",
            form,
            ConfirmDestructive::Off,
            (false, true, None),
        ),
    ]
}

#[tokio::test]
async fn legacy_policies_handle_capable_plain_and_older_clients() {
    for case in legacy_cases() {
        let upstream = memory();
        upstream.respond(Method::DELETE, "/api/v3/series/{id}", 200, json!({}));
        let mut mcp = LegacyMcp::open(
            &upstream,
            confirming(case.policy),
            case.version,
            case.capabilities.clone(),
        )
        .await;
        let (call, elicited) = mcp
            .call(TOOL, arguments(), LegacyReply::Result(accept()))
            .await;
        let label = format!("{} {} {:?}", case.version, case.capabilities, case.policy);
        assert_eq!(elicited.is_some(), case.should_elicit, "{label}");
        if let Some(prefix) = case.error_prefix {
            assert!(call.error_text().starts_with(prefix), "{label}: {call:?}");
        } else {
            call.assert_ok();
        }
        let want: Vec<String> =
            std::iter::repeat_n(SENT.to_owned(), usize::from(case.should_run)).collect();
        assert_eq!(mcp.sent(), want, "{label}");
    }
}

#[tokio::test]
async fn legacy_non_destructive_tool_runs_without_elicitation() {
    let upstream = memory();
    upstream.respond(Method::GET, "/api/v3/tag", 200, json!([]));
    let mut mcp = LegacyMcp::open(
        &upstream,
        confirming(ConfirmDestructive::Require),
        "2025-06-18",
        json!({"elicitation": {"form": {}}}),
    )
    .await;
    let (call, elicited) = mcp
        .call(
            "sonarr_list_tags",
            json!({}),
            LegacyReply::Result(decline()),
        )
        .await;
    assert!(elicited.is_none(), "read-only tool must not elicit");
    call.assert_ok();
    assert_eq!(mcp.sent(), ["GET /api/v3/tag"]);
}
