//! The Codex endings that are not the model at capacity, each charged and
//! routed as it is today, and the usage-limit refusal that still wins. These
//! guards pass before the fix and must keep passing after it.
// §FS-rhei-provider-unavailability.4

#[cfg(unix)]
use super::provider_limit_support::*;
use super::provider_unavailable_claude_code_support::{
    assert_not_recognized, record_of, run_in, run_once, task_wait, MODES, TASK,
};
#[cfg(unix)]
use super::provider_unavailable_claude_code_support::{finish, start, starts, STREAM_OUT};
use super::provider_unavailable_codex_support::*;

/// A named stream and the session that plays it.
type Case = (&'static str, fn() -> Capacity);

/// Only the one sentence, exactly and whole, in the last `error` event, with
/// nothing the model produced after it: near misses, a later different error, a
/// reconnect notice alone, the sentence only in `turn.failed`, an answer after
/// the notice, and the same stream from another family all stay charged,
/// through the single worker and the pool. §FS-rhei-agents.2.5
// §FS-rhei-provider-unavailability §FS-rhei-agents.5.2.2
#[test]
fn codex_endings_that_are_not_the_model_at_capacity_stay_charged() {
    let cases: [Case; 9] = [
        ("prefix", || Capacity::codex(&with_message(ANSWERED, &format!("Error: {CAPACITY}")))),
        ("suffix", || {
            Capacity::codex(&with_message(ANSWERED, &format!("{CAPACITY} Retry later.")))
        }),
        ("second-line", || {
            Capacity::codex(&with_message(ANSWERED, &format!("{CAPACITY}\nRetry later.")))
        }),
        ("case", || Capacity::codex(&with_message(ANSWERED, &CAPACITY.to_lowercase()))),
        ("later-error", || {
            let later = error_event("stream disconnected before completion");
            Capacity::codex(&after_the_error(ANSWERED, later))
        }),
        ("reconnecting", || Capacity::codex(&with_message(ANSWERED, "Reconnecting... 1/5"))),
        ("turn-failed-only", || Capacity::codex(&without(ANSWERED, is_error))),
        // Note 5 of the approval: the model produced something after the notice.
        ("answered-after", || Capacity::codex(&after_the_error(ANSWERED, answer_item()))),
        ("claude-code", || Capacity { family: "claude-code", ..Capacity::codex(ANSWERED) }),
    ];
    for (case, outage) in cases {
        for mode in [MODES[0], MODES[2]] {
            let fixture = outage().in_mode(mode).fixture(&name(mode, case));
            let pass = run_in(&fixture, case, mode);
            assert_not_recognized(&fixture, &pass, mode, "exited", true);
        }
    }
}

/// Stderr and non-JSON stdout contribute nothing: the sentence printed there,
/// with no `error` event carrying it, is an ordinary failure. §FS-rhei-provider-unavailability
#[test]
fn the_sentence_outside_a_stdout_error_event_stays_charged() {
    let silent = without(ANSWERED, |event| is_error(event) || is_turn_failed(event));
    let on_stderr = Capacity { stderr: format!("{CAPACITY}\n"), ..Capacity::codex(&silent) };
    let plain = Capacity::codex(&format!("{silent}{CAPACITY}\n"));
    for (case, outage) in [("stderr", on_stderr), ("plain-stdout", plain)] {
        let fixture = outage.fixture(&format!("codex-capacity-{case}"));
        let pass = run_once(&fixture, case);
        assert_not_recognized(&fixture, &pass, MODES[0], "exited", true);
    }
}

/// Without `--continue-on-error` an ending that is not recognized aborts the
/// run as any failed worker does. §FS-rhei-agents.5.2.1 §FS-rhei-run.3
#[test]
fn a_near_miss_without_continue_on_error_aborts_the_run_as_today() {
    let stream = with_message(ANSWERED, &format!("{CAPACITY} Retry later."));
    let fixture = Capacity::codex(&stream).fixture("codex-near-miss-aborts");
    let pass = run_in(&fixture, "strict", MODES[1]);
    assert_not_recognized(&fixture, &pass, MODES[1], "exited", true);
    assert_eq!(pass.code, Some(1), "{}", pass.said());
    pass.assert_says(&format!("agent exited with code 1 for task {TASK}"));
}

/// A session that exits `0` is one Codex considered finished: the output check
/// deals with it, whatever its stream says. §FS-rhei-provider-unavailability.4
#[test]
fn a_capacity_stream_that_exits_zero_stays_charged() {
    for mode in [MODES[0], MODES[2]] {
        let outage = Capacity { code: 0, ..Capacity::codex(ANSWERED) }.in_mode(mode);
        let fixture = outage.fixture(&name(mode, "exit-zero"));
        let pass = run_in(&fixture, "exit-zero", mode);
        assert_not_recognized(&fixture, &pass, mode, "exited", true);
        pass.assert_says("required outputs are missing");
    }
}

/// A target with no provider segment has nothing to key the wait on, and
/// nothing is derived from a Codex model. §FS-rhei-provider-unavailability.4
#[test]
fn a_codex_target_with_no_provider_stays_charged() {
    for mode in [MODES[0], MODES[2]] {
        let outage = Capacity { target: TARGET_WITH_NO_PROVIDER, ..Capacity::codex(ANSWERED) };
        let fixture = outage.in_mode(mode).fixture(&name(mode, "no-provider"));
        let pass = run_in(&fixture, "no-provider", mode);
        assert_not_recognized(&fixture, &pass, mode, "exited", true);
    }
}

/// A session the engine timed out ended by the engine's hand, whatever its
/// stream said before that. §FS-rhei-provider-unavailability
#[test]
fn a_timed_out_codex_session_stays_charged() {
    for mode in [MODES[0], MODES[2]] {
        let outage =
            Capacity { agent_timeout: Some("2s"), linger: 20, ..Capacity::codex(ANSWERED) };
        let fixture = outage.in_mode(mode).fixture(&name(mode, "timed-out"));
        let pass = run_in(&fixture, "timed-out", mode);
        assert_not_recognized(&fixture, &pass, mode, "timed out", true);
    }
}

/// A run interrupted while the session lingers after its capacity stream is an
/// interruption, never a recognized ending. §FS-rhei-provider-unavailability
/// §FS-rhei-run.3.2
#[cfg(unix)]
#[test]
fn an_interrupted_codex_session_is_not_recognized() {
    for mode in [MODES[0], MODES[2]] {
        let outage = Capacity { linger: 20, ..Capacity::codex(ANSWERED) }.in_mode(mode);
        let fixture = outage.fixture(&name(mode, "interrupted"));
        let mut run = start(&fixture, "interrupted", &mode.args());
        let started = mode.tasks().len();
        wait_for("the capacity stream before the interrupt", &mut run, || {
            fixture.root.join(STREAM_OUT).exists() && starts(&fixture) == started
        });
        let pid = run.child().id().to_string();
        assert!(std::process::Command::new("kill")
            .args(["-INT", &pid])
            .status()
            .unwrap()
            .success());
        let pass = finish(&fixture, "interrupted", run);
        assert_eq!(pass.code, Some(130), "{mode:?} {}", pass.said());
        assert_not_recognized(&fixture, &pass, mode, "interrupted", false);
    }
}

/// A stream that also carries Codex's usage-limit refusal parks as a refusal
/// until its reset instant: the refusal is checked first, and its reset beats a
/// backoff. §FS-rhei-agents.2.5 §FS-rhei-agents.2.3 §FS-rhei-provider-unavailability.4
#[test]
fn the_usage_limit_refusal_in_the_same_stream_wins() {
    let stream = before_the_error(ANSWERED, error_event(USAGE_LIMIT));
    let fixture = Capacity::codex(&stream).fixture("codex-refusal-wins");
    let pass = run_once(&fixture, "refusal");
    let record = record_of(&fixture, &pass, TASK);
    assert_eq!(record["ending"], "provider_limited", "{record:#}; {}", pass.said());
    assert_eq!(record["attempt_charged"], false, "{record:#}");
    let wait = task_wait(&fixture, "1");
    assert!(wait.get("kind").is_none(), "a limit, not a backoff: {wait:#}");
    assert_eq!(wait["signal"], USAGE_LIMIT, "{wait:#}");
    let deadline = wait["nextAttemptAt"].as_str().unwrap_or_default();
    assert!(deadline.starts_with("2099-01-0"), "the reset instant: {wait:#}");
    pass.assert_never_says("the provider was unavailable");
}
