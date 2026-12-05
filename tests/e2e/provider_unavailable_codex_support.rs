//! A fake `codex` whose model is at capacity, and the runs that watch rhei
//! judge how its session ended.
//!
//! The streams are codex-cli 0.159.3's `exec --json` events, in the shapes of
//! its `exec_events.rs` and as the agent-grounds/rhei#816 report quotes them:
//! the session's completed items, then the `error` event carrying Codex's fixed
//! text for its typed `ServerOverloaded` error, then `turn.failed`, and exit
//! `1`. They are reconstructed from that report rather than captured, and the
//! fixture exits `1` unless a case says otherwise.
// §FS-rhei-provider-unavailability.4 §FS-rhei-provider-unavailability.3 §FS-rhei-agents.3.2.3

use super::provider_limit_support::*;
use super::provider_unavailable_claude_code_support::{
    record_of, task_wait, Mode, PROVIDER_BACK, STREAM_OUT, TWO_TASKS,
};
use super::provider_unavailable_pi_support::{backoff, Pass};
use super::*;
use serde_json::{json, Value};

/// Six minutes of work - reasoning, a command, a message - then the model at
/// capacity: the report's ending.
pub(super) const ANSWERED: &str =
    include_str!("fixtures/provider_unavailable_codex/capacity-answered.jsonl");
/// Turned away before the model produced anything.
pub(super) const UNANSWERED: &str =
    include_str!("fixtures/provider_unavailable_codex/capacity-unanswered.jsonl");

/// Codex's fixed text for its `ServerOverloaded` error: the signal.
pub(super) const CAPACITY: &str = "Selected model is at capacity. Please try a different model.";

/// A `codex` profile with a resolved provider, as `cdx[high]:openai:gpt-6.1-sol`
/// is in the report. §FS-rhei-run.3.3
pub(super) const TARGET: &str = "cdx:openai:gpt-6.1-sol";

/// A bare model: nothing keys a wait, and nothing is derived from the model.
/// §FS-rhei-provider-unavailability.4
pub(super) const TARGET_WITH_NO_PROVIDER: &str = "cdx:gpt-6.1-sol";

/// Codex's absolute-date usage-limit sentence, far enough out to be a future
/// reset on any runner's local zone. §FS-rhei-agents.2.3
pub(super) const USAGE_LIMIT: &str = "You've hit your usage limit. Visit \
     https://chatgpt.com/codex/settings/usage to purchase more credits or try again at \
     Jan 1st, 2099 11:19 PM.";

/// The warning's `{charge}` for a session the model had worked in.
pub(super) const ANSWERED_CHARGE: &str =
    "attempt charged, because the provider answered this session";
/// The warning's `{charge}` for the visit's first ending the model never answered.
pub(super) const FREE_CHARGE: &str = "no attempt charged (free 1 of 6 on this visit)";

fn events(stream: &str) -> Vec<Value> {
    stream.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
}

fn join(events: &[Value]) -> String {
    events.iter().fold(String::new(), |mut stream, event| {
        stream.push_str(&event.to_string());
        stream.push('\n');
        stream
    })
}

pub(super) fn is_error(event: &Value) -> bool {
    event["type"] == "error"
}

pub(super) fn is_turn_failed(event: &Value) -> bool {
    event["type"] == "turn.failed"
}

/// A top-level `error` event: Codex's own notice, never the model's.
pub(super) fn error_event(message: &str) -> Value {
    json!({"type": "error", "message": message})
}

/// A completed item the model produced: an answer. §FS-rhei-provider-unavailability.3
pub(super) fn answer_item() -> Value {
    json!({"type": "item.completed",
           "item": {"id": "item_9", "type": "agent_message", "text": "Picking the work back up."}})
}

/// `stream` with every event `drop` selects left out.
pub(super) fn without(stream: &str, drop: impl Fn(&Value) -> bool) -> String {
    join(&events(stream).into_iter().filter(|event| !drop(event)).collect::<Vec<_>>())
}

/// `stream` with the capacity `error` event's message, and `turn.failed`'s,
/// replaced by `message`.
pub(super) fn with_message(stream: &str, message: &str) -> String {
    let mut events = events(stream);
    for event in &mut events {
        if is_error(event) {
            event["message"] = message.into();
        } else if is_turn_failed(event) {
            event["error"]["message"] = message.into();
        }
    }
    join(&events)
}

/// `stream` with `event` right after its last `error` event.
pub(super) fn after_the_error(stream: &str, event: Value) -> String {
    let mut events = events(stream);
    let last = events.iter().rposition(is_error).expect("an error event");
    events.insert(last + 1, event);
    join(&events)
}

/// `stream` with `event` right before its first `error` event.
pub(super) fn before_the_error(stream: &str, event: Value) -> String {
    let mut events = events(stream);
    let first = events.iter().position(is_error).expect("an error event");
    events.insert(first, event);
    join(&events)
}

/// The session a back model gives: one answer and a completed turn.
fn back_stream() -> String {
    join(&[
        json!({"type": "thread.started", "thread_id": "019ae9c4-6f1d-7a43-9c2e-3b5d0f816aff"}),
        json!({"type": "turn.started"}),
        json!({"type": "item.completed",
               "item": {"id": "item_0", "type": "agent_message", "text": "Done."}}),
        json!({"type": "turn.completed",
               "usage": {"input_tokens": 0, "cached_input_tokens": 0, "output_tokens": 0}}),
    ])
}

/// What one fixture `codex` does each time it is spawned, until the test writes
/// `PROVIDER_BACK`.
pub(super) struct Capacity {
    pub family: &'static str,
    pub target: &'static str,
    /// What the session prints on stdout.
    pub stream: String,
    /// What the session prints on stderr.
    pub stderr: String,
    pub code: i32,
    /// The state's `attempts:`.
    pub attempts: u32,
    /// The state's `agent_timeout`, when the session must outlive it.
    pub agent_timeout: Option<&'static str>,
    /// Seconds the session stays alive after its stream.
    pub linger: u64,
    /// The plan's tickets, every one in `working`.
    pub tasks: &'static [(&'static str, &'static str)],
    /// Whether `working` lets its tickets run at once, which the pool needs.
    pub concurrent: bool,
}

impl Capacity {
    pub fn codex(stream: &str) -> Self {
        Self {
            family: "codex",
            target: TARGET,
            stream: stream.to_string(),
            stderr: String::new(),
            code: 1,
            attempts: 2,
            agent_timeout: None,
            linger: 0,
            tasks: SINGLE_TASK,
            concurrent: false,
        }
    }

    /// The plan `mode` runs: one ticket, or two that fill both pool slots.
    pub fn in_mode(self, mode: Mode) -> Self {
        if mode.pool {
            Self { tasks: TWO_TASKS, concurrent: true, ..self }
        } else {
            self
        }
    }

    pub fn fixture(self, name: &str) -> ProviderFixture {
        let timeout = self
            .agent_timeout
            .map(|timeout| format!("    agent_timeout: {timeout}\n"))
            .unwrap_or_default();
        let concurrent = if self.concurrent { "    concurrent: true\n" } else { "" };
        let machine = format!(
            "name: codex-capacity\nversion: 1\nstates:\n  working:\n    initial: true\n{concurrent}    \
             target: {target}\n    attempts: {attempts}\n{timeout}    outputs:\n      - name: finding\n        \
             path: runtime/exports/{{task_id}}/finding.md\n  completed:\n    final: true\n\
             transitions:\n  - from: working\n    to: completed\n",
            target = self.target,
            attempts = self.attempts,
        );
        let body = format!(
            r#"root = pathlib.Path(env('RHEI_ROOT'))
runtime = root / 'runtime'
append(runtime / 'starts.txt', env('RHEI_ATTEMPT') + '\n')
back = (root / {back:?}).exists()
if back:
    write(runtime / 'exports' / env('RHEI_TASK_ID') / 'finding.md', 'found\n')
    result('done\n')
sys.stdout.write({answered:?} if back else {stream:?})
sys.stdout.flush()
sys.stderr.write('' if back else {stderr:?})
sys.stderr.flush()
write(root / {out:?}, 'out\n')
time.sleep(0 if back else {linger})
raise SystemExit(0 if back else {code})
"#,
            back = PROVIDER_BACK,
            answered = back_stream(),
            stream = self.stream,
            stderr = self.stderr,
            out = STREAM_OUT,
            linger = self.linger,
            code = self.code,
        );
        let fixture = ProviderFixture::new(name, self.tasks, &machine, &body);
        let command: Value = serde_json::from_str(&fixture_command(&fixture.agent)).unwrap();
        fs::write(
            fixture.root.join(".agent-grounds/rhei/settings.json"),
            json!({"agents": {"cdx": {
                "family": self.family,
                "command": command,
                "stdin_prompt": true,
                "timeout": "30s"
            }}})
            .to_string(),
        )
        .unwrap();
        fixture
    }
}

/// The test directory's name for `case` in `mode`.
pub(super) fn name(mode: Mode, case: &str) -> String {
    let pool = if mode.pool { "pool" } else { "single" };
    let flag = if mode.continue_on_error { "coe" } else { "strict" };
    format!("codex-{case}-{pool}-{flag}")
}

/// Start a run in `mode` that is not `--until-idle`, so it sleeps through a wait
/// and spawns the ticket again itself once the wait ends. §FS-rhei-run.3.3
pub(super) fn start_live(fixture: &ProviderFixture, name: &str, mode: Mode) -> RunningChild {
    let mut command = rhei_command(fixture.root.join(".home"));
    command.arg("--state-machine").arg(&fixture.machine).arg("run").arg(&fixture.root);
    command.args(["--no-tui", "--no-dashboard", "--json"]);
    command.args(mode.args());
    RunningChild::spawn(&mut command, &fixture.dir, name)
}

/// The capacity warning for `task`, up to its charge clause. §FS-rhei-agents.3.2.1
pub(super) fn capacity_warning(task: &str, charge: &str) -> String {
    format!(
        "warning: the provider was unavailable for task {task} in state 'working': \
         codex reported the model at capacity ({CAPACITY}); {charge}"
    )
}

/// What a recognized first ending leaves for every ticket of `mode`, charged as
/// `charged` says: a record with the real exit code and the sentence, a
/// one-minute wait on `cdx` on `openai`, both lines, and the ticket in its
/// state. §FS-rhei-agents.8.4 §FS-rhei-run.3.3
pub(super) fn assert_waits(fixture: &ProviderFixture, pass: &Pass, mode: Mode, charged: bool) {
    for (local, task) in mode.tasks() {
        let record = record_of(fixture, pass, task);
        assert_eq!(
            record["ending"],
            "provider_unavailable",
            "{mode:?} {task}: the capacity ending is the provider's, not the attempt's: \
             {record:#}; {}",
            pass.said()
        );
        assert_eq!(record["code"], 1, "{mode:?} {record:#}");
        assert_eq!(record["attempt_charged"], charged, "{mode:?} {record:#}");
        assert_eq!(record["charged"], u64::from(charged), "{mode:?} {record:#}");
        assert_eq!(record["unavailable"], 1, "{mode:?} {record:#}");
        assert_eq!(record["signal"], CAPACITY, "{mode:?} {record:#}");
        let wait = task_wait(fixture, local);
        assert_eq!(wait["kind"], "unavailable", "{mode:?} {wait:#}; {}", pass.said());
        assert_eq!(wait["identity"], json!({"agent": "cdx", "provider": "openai"}));
        assert_eq!(wait["signal"], CAPACITY, "{mode:?} {wait:#}");
        assert!((backoff(&wait) - 60).abs() <= 1, "{mode:?} one minute: {wait:#}");
        let deadline = wait["nextAttemptAt"].as_str().unwrap();
        let charge = if charged { ANSWERED_CHARGE } else { FREE_CHARGE };
        pass.assert_says(&capacity_warning(task, charge));
        pass.assert_says(&format!("waiting: cdx on openai starts again after {deadline}"));
    }
    pass.assert_never_says("agent exited with code 1");
    pass.assert_never_says("required outputs are missing");
    pass.assert_never_says("gave up retrying");
    assert!(!pass.events.iter().any(|event| event["event"] == "task_outputs_missing"));
    assert_eq!(pass.code, Some(3), "{mode:?}: until-idle reports the wait; {}", pass.said());
    assert_eq!(pass.stop()["idle_blocker"], "provider_unavailable", "{mode:?}");
    assert_all_tasks_in_state(&fixture.root, &fixture.machine, "working");
}
