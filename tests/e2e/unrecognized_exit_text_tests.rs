//! An agent exit nothing recognizes says why: the error line and the abort
//! quote the last error text the agent's own stream carried (agent-grounds/rhei#795).
//!
//! Each fake agent exits `1` on a state with no `exit_code` route. The Codex
//! stream ends in a dropped connection; the Claude Code one is the `401` give-up,
//! which is deliberately not `provider_unavailable`. Neither reaches a provider.
//! Codex's capacity sentence is not used: it is recognized as an outage and waits
//! (§FS-rhei-provider-unavailability.4).
// §FS-rhei-run.3.9 §FS-rhei-run.3

use super::provider_unavailable_claude_code_support::*;
use super::provider_unavailable_pi_support::Pass;
use serde_json::{json, Value};

/// A dropped stream, as `codex exec --json` ends a session whose connection it
/// lost: no recognizer matches it, so nothing but the quote says why.
const DISCONNECTED: &str = "stream disconnected before completion: \
    error sending request for url (https://api.openai.com/v1/responses)";

/// The text of `STATUS_401`'s `is_api_error_message` event.
const UNAUTHORIZED: &str = "Failed to authenticate. API Error: 401 fake status 401";

/// A Codex stream with an unrelated error item first, then the top-level
/// `error` event and the `turn.failed` that carries the same message.
fn codex_disconnected_stream() -> String {
    [
        json!({"type": "thread.started", "thread_id": "fake"}),
        json!({"type": "turn.started"}),
        json!({"type": "item.completed", "item": {"id": "item_0", "type": "error",
            "message": "a tool's own failure, not the session's"}}),
        json!({"type": "error", "message": DISCONNECTED}),
        json!({"type": "turn.failed", "error": {"message": DISCONNECTED}}),
    ]
    .iter()
    .fold(String::new(), |stream, event| stream + &event.to_string() + "\n")
}

/// A Codex stream that carried no error event at all.
fn codex_silent_stream() -> String {
    [json!({"type": "thread.started", "thread_id": "fake"}), json!({"type": "turn.started"})]
        .iter()
        .fold(String::new(), |stream, event| stream + &event.to_string() + "\n")
}

fn codex(stream: &str) -> Outage {
    Outage { family: "codex", target: "cld:openai:gpt-5", ..Outage::claude(stream) }
}

/// The run's error lines, each as `--json` carries it.
fn error_lines(pass: &Pass) -> Vec<String> {
    pass.events
        .iter()
        .filter(|event| event["event"] == "message" && event["level"] == "error")
        .filter_map(|event| event["text"].as_str())
        .map(|text| text.trim().to_string())
        .filter(|text| text.starts_with("error: agent exited"))
        .collect()
}

/// The message of the error the run ended with, which `--json` writes to stderr.
fn abort_message(pass: &Pass) -> Option<String> {
    pass.output.lines().find_map(|line| {
        let value: Value = serde_json::from_str(line).ok()?;
        value["error"]["message"].as_str().map(str::to_string)
    })
}

/// How the abort names the worker: the single worker names its agent.
fn who(mode: Mode, agent: &str) -> String {
    if mode.pool {
        "agent".to_string()
    } else {
        format!("agent '{agent}'")
    }
}

/// What `mode`'s pass gets wrong against §FS-rhei-run.3.9: every error line
/// quotes `text`, and an abort, where the mode has one, quotes it before the
/// `--continue-on-error` advice. Empty when it says why.
fn misquotes(pass: &Pass, mode: Mode, agent: &str, text: &str) -> Vec<String> {
    let mut wrong = vec![];
    let lines = error_lines(pass);
    if lines.is_empty() {
        wrong.push(format!("{mode:?}: no error line; {}", pass.output));
    }
    for line in &lines {
        let quoted = mode.tasks().iter().any(|(_, task)| {
            *line == format!("error: agent exited with code 1 for task {task}: {text}")
        });
        if !quoted {
            wrong.push(format!("{mode:?}: the error line should quote {text:?}: {line:?}"));
        }
    }
    if !mode.continue_on_error {
        let message = abort_message(pass).unwrap_or_default();
        let who = who(mode, agent);
        let quoted = mode.tasks().iter().any(|(_, task)| {
            message.starts_with(&format!("{who} exited with code 1 for Task {task}: {text}"))
        });
        if !quoted || !message.contains("Use --continue-on-error to skip failures.") {
            wrong.push(format!("{mode:?}: the abort should quote {text:?}: {message:?}"));
        }
        if pass.code != Some(1) {
            wrong.push(format!("{mode:?}: exit {:?}, not 1", pass.code));
        }
    }
    wrong
}

/// Every mode, run on `outage`'s stream, says `text`.
fn assert_every_mode_quotes(case: &str, outage: fn() -> Outage, text: &str) {
    let mut wrong = vec![];
    for mode in MODES {
        let fixture = mode.outage(outage()).fixture(&mode.name(case));
        let pass = run_in(&fixture, case, mode);
        wrong.extend(misquotes(&pass, mode, "cld", text));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Codex lost its connection, an ending nothing recognizes. The single worker
/// and the pool, with and without `--continue-on-error`, quote its error text.
// §FS-rhei-run.3.9
#[test]
fn an_unrecognized_codex_exit_quotes_the_streams_error_text() {
    assert_every_mode_quotes(
        "codex-disconnected",
        || codex(&codex_disconnected_stream()),
        DISCONNECTED,
    );
}

/// Claude Code's `401` give-up is not an outage, so nothing else will say why:
/// the lines quote its `is_api_error_message` text.
// §FS-rhei-run.3.9
#[test]
fn an_unrecognized_claude_code_exit_quotes_the_streams_error_text() {
    assert_every_mode_quotes("401-quoted", || Outage::claude(STATUS_401), UNAUTHORIZED);
}

/// A stream that carried no error text leaves every line as it read before.
// §FS-rhei-run.3.9
#[test]
fn an_exit_whose_stream_carried_no_error_text_stays_bare() {
    for mode in MODES {
        let fixture = mode.outage(codex(&codex_silent_stream())).fixture(&mode.name("codex-bare"));
        let pass = run_in(&fixture, "bare", mode);
        let lines = error_lines(&pass);
        assert!(!lines.is_empty(), "{mode:?}: an error line; {}", pass.output);
        for line in &lines {
            assert!(
                mode.tasks()
                    .iter()
                    .any(|(_, task)| *line
                        == format!("error: agent exited with code 1 for task {task}")),
                "{mode:?}: the line stays bare: {line:?}"
            );
        }
        if !mode.continue_on_error {
            let message = abort_message(&pass).unwrap_or_default();
            let who = who(mode, "cld");
            assert!(
                mode.tasks().iter().any(|(_, task)| message
                    == format!(
                        "{who} exited with code 1 for Task {task}. Use --continue-on-error to skip failures."
                    )),
                "{mode:?}: the abort stays bare: {message:?}"
            );
        }
    }
}
