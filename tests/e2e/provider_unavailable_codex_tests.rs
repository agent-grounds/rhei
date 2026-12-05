//! A Codex session turned away by a model at capacity waits and is spawned
//! again in the same run, instead of sitting idle until a person restarts the
//! run (agent-grounds/rhei#816).
//!
//! Without the recognition the session's exit `1` is an ordinary failed
//! attempt: recorded `exited`, routed as an error, and nothing spawns it again
//! for the rest of the pass; without `--continue-on-error` the run aborts. What
//! is charged does not change: a session the model had worked in stays charged.
// §FS-rhei-provider-unavailability.4 §FS-rhei-agents.3.2.1 §FS-rhei-agents.3.2.3 §FS-rhei-run.3.3

use super::provider_limit_support::*;
use super::provider_unavailable_claude_code_support::{
    finish, record_of, run_in, run_once, starts, task_wait, MODES, PROVIDER_BACK, TASK,
};
use super::provider_unavailable_codex_support::*;
use super::*;
use serde_json::Value;

/// The report's ending: forty-four minutes of work, then the model at capacity,
/// exit `1`. The visit's attempt is charged, because the model had answered,
/// and the ticket waits a minute on `cdx` and `openai` instead of failing. A run
/// before the deadline starts nothing; the run after it finishes the ticket.
// §FS-rhei-provider-unavailability.4 §FS-rhei-agents.3.2.1 §FS-rhei-agents.8.4 §FS-rhei-run.3.3
// §FS-rhei-run-json.2.1
#[test]
#[ignore = "red until #816: a Codex capacity ending is recorded exited and fails instead of \
            waiting; implement removes this"]
fn a_codex_session_turned_away_at_capacity_after_work_is_charged_and_waits() {
    let fixture = Capacity::codex(ANSWERED).fixture("codex-capacity-waits");
    let first = run_once(&fixture, "first");
    assert_waits(&fixture, &first, MODES[0], true);
    let record = record_of(&fixture, &first, TASK);
    // The footer keeps the plain exit. §FS-rhei-agents.8.4
    let log = fs::read_to_string(record["log"].as_str().unwrap()).unwrap();
    let footer = log.rsplit("=== exit ===").next().unwrap();
    assert!(footer.contains("code: 1") && !footer.contains("provider"), "{footer}");
    let released = first.event("slot_released");
    assert_eq!(released["outcome"], "provider_unavailable", "{released:#}");
    assert_eq!(released["provider"], "openai", "{released:#}");
    assert!(!first.events.iter().any(|event| event["outcome"] == "failed"), "{}", first.said());
    let journal = fs::read_to_string(fixture.root.join("runtime/transitions.log")).unwrap();
    assert!(journal.contains("outcome=provider_unavailable"), "{journal}");

    let early = run_once(&fixture, "before-the-deadline");
    assert_eq!(early.code, Some(3), "{}", early.said());
    assert_eq!(starts(&fixture), 1, "nothing starts before the deadline; {}", early.said());

    expire_provider_deadlines(&fixture.root);
    fs::write(fixture.root.join(PROVIDER_BACK), "").unwrap();
    let back = run_once(&fixture, "model-back");
    back.assert_says(&format!(
        "Re-spawning Task {TASK} in state 'working': attempt 2 of 2; \
         the previous attempt found its provider unavailable ({CAPACITY})"
    ));
    assert_eq!(back.code, Some(0), "{}", back.said());
    assert_all_tasks_in_state(&fixture.root, &fixture.machine, "completed");
    assert!(!markdown_text(&fixture.root).contains("providerLimits:"), "{}", back.said());
}

/// The single worker and the pool, with and without `--continue-on-error`,
/// give the same answer: the capacity ending settles before any routing, so the
/// run never aborts on it and never takes the error route. §FS-rhei-agents.5.2.1
// §FS-rhei-provider-unavailability.4 §FS-rhei-agents.3.2.1 §FS-rhei-agents.5.2.2 §FS-rhei-run.3
#[test]
#[ignore = "red until #816: in every run mode a Codex capacity ending fails or aborts instead \
            of waiting; implement removes this"]
fn a_capacity_ending_waits_through_the_single_worker_and_the_pool() {
    for mode in MODES {
        let fixture = Capacity::codex(ANSWERED).in_mode(mode).fixture(&name(mode, "answered"));
        let pass = run_in(&fixture, "first", mode);
        assert_waits(&fixture, &pass, mode, true);
    }
}

/// The issue's own complaint: once the backoff ends, the run that saw the
/// capacity ending spawns the step again by itself - no restart, no other agent
/// killed. Through the single worker and the pool, with and without
/// `--continue-on-error`. §FS-rhei-run.3.3 §FS-rhei-run.5.1
// §FS-rhei-provider-unavailability.4 §FS-rhei-agents.3.2.1
#[test]
#[ignore = "red until #816: the run never writes a wait for a Codex capacity ending, so \
            nothing spawns the step again; implement removes this"]
fn the_same_run_spawns_the_step_again_once_the_wait_ends() {
    for mode in MODES {
        let fixture = Capacity::codex(ANSWERED).in_mode(mode).fixture(&name(mode, "same-run"));
        let mut run = start_live(&fixture, "live", mode);
        let tickets = mode.tasks().len();
        wait_for_provider_waits(&fixture.root, &mut run, tickets);
        assert_eq!(starts(&fixture), tickets, "{mode:?}: one start each before the wait");
        fs::write(fixture.root.join(PROVIDER_BACK), "").unwrap();
        expire_provider_deadlines(&fixture.root);
        let pass = finish(&fixture, "live", run);
        assert_eq!(pass.code, Some(0), "{mode:?} {}", pass.said());
        for (_, task) in mode.tasks() {
            pass.assert_says(&format!(
                "Re-spawning Task {task} in state 'working': attempt 2 of 2; \
                 the previous attempt found its provider unavailable ({CAPACITY})"
            ));
        }
        assert_eq!(starts(&fixture), 2 * tickets, "{mode:?}: spawned again once; {}", pass.said());
        assert_all_tasks_in_state(&fixture.root, &fixture.machine, "completed");
        assert!(!markdown_text(&fixture.root).contains("providerLimits:"), "{}", pass.said());
    }
}

/// A session Codex turned away before the model produced anything never began
/// the work, so it is free under the visit's count of six, and the re-spawn is
/// still the visit's first attempt. §FS-rhei-provider-unavailability.3
// §FS-rhei-agents.3.2.3 §FS-rhei-provider-unavailability.4
#[test]
#[ignore = "red until #816: a Codex session turned away at capacity before any answer is \
            charged as a failure instead of free; implement removes this"]
fn a_session_turned_away_before_any_answer_is_free() {
    for mode in [MODES[0], MODES[2]] {
        let fixture = Capacity::codex(UNANSWERED).in_mode(mode).fixture(&name(mode, "unanswered"));
        let pass = run_in(&fixture, "first", mode);
        assert_waits(&fixture, &pass, mode, false);
    }
    let fixture = Capacity::codex(UNANSWERED).fixture("codex-capacity-free-respawn");
    run_once(&fixture, "first");
    expire_provider_deadlines(&fixture.root);
    fs::write(fixture.root.join(PROVIDER_BACK), "").unwrap();
    let back = run_once(&fixture, "model-back");
    back.assert_says(&format!(
        "Re-spawning Task {TASK} in state 'working': attempt 1 of 2; \
         the previous attempt found its provider unavailable ({CAPACITY})"
    ));
    assert_all_tasks_in_state(&fixture.root, &fixture.machine, "completed");
}

/// A charged capacity ending that spends the visit's last attempt halts on the
/// non-zero exit as a Claude Code give-up does: the warning, then the
/// exhaustion line and `task_outputs_missing` naming the artifact left
/// unwritten, and no wait, because no spawn follows it.
// §FS-rhei-agents.3.2.1 §FS-rhei-agents.3.2.3 §FS-rhei-run-json.2.1
#[test]
#[ignore = "red until #816: a Codex capacity ending on the last attempt reads as an ordinary \
            failure instead of a recognized ending that halts; implement removes this"]
fn a_charged_capacity_ending_on_the_last_attempt_halts_naming_the_missing_outputs() {
    for mode in MODES {
        let outage = Capacity { attempts: 1, ..Capacity::codex(ANSWERED) }.in_mode(mode);
        let fixture = outage.fixture(&name(mode, "last"));
        let pass = run_in(&fixture, "last", mode);
        let record = record_of(&fixture, &pass, TASK);
        assert_eq!(
            record["ending"],
            "provider_unavailable",
            "{mode:?} {record:#}; {}",
            pass.said()
        );
        assert_eq!(record["code"], 1, "{mode:?} {record:#}");
        assert_eq!(record["attempt_charged"], true, "{mode:?} {record:#}");
        assert_eq!(record["charged"], 1, "{mode:?} {record:#}");
        assert_eq!(record["unavailable"], 1, "{mode:?} {record:#}");
        pass.assert_says(&capacity_warning(TASK, ANSWERED_CHARGE));
        let finding = format!("finding (runtime/exports/{TASK}/finding.md)");
        pass.assert_says(&format!("halting Task {TASK} in state 'working': "));
        pass.assert_says(&format!(
            "spent on this visit and the completion condition is still unmet: {finding}"
        ));
        pass.assert_says(&format!("run: rhei retry {TASK}"));
        assert_eq!(task_wait(&fixture, "1"), Value::Null, "{mode:?}: no wait; {}", pass.said());
        let of_task = |name: &str| {
            pass.events.iter().find(|e| e["event"] == name && e["task"] == TASK).cloned()
        };
        let missing = of_task("task_outputs_missing").unwrap_or_else(|| panic!("{}", pass.said()));
        assert_eq!(missing["entries"][0], finding.as_str(), "{missing:#}");
        let released = of_task("slot_released").unwrap_or_else(|| panic!("{}", pass.said()));
        assert_eq!(released["outcome"], "provider_unavailable", "{released:#}");
        assert!(released.get("next_attempt_at").is_none(), "{released:#}");
        assert_all_tasks_in_state(&fixture.root, &fixture.machine, "working");
    }
}

/// A notice the session survived is never the verdict: a `Reconnecting...`
/// `error` event before the capacity one leaves the last `error` event the
/// sentence, so the ending is still recognized. §FS-rhei-provider-unavailability.4
#[test]
#[ignore = "red until #816: a Codex capacity ending after a survived reconnect notice is not \
            recognized; implement removes this"]
fn a_reconnect_notice_before_the_capacity_event_does_not_hide_it() {
    let stream = before_the_error(ANSWERED, error_event("Reconnecting... 1/5"));
    let fixture = Capacity::codex(&stream).fixture("codex-capacity-after-reconnect");
    let pass = run_once(&fixture, "first");
    assert_waits(&fixture, &pass, MODES[0], true);
}
