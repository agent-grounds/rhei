//! A Claude Code invocation's session id is recorded however the invocation
//! ended, not only when it reached its closing `result` event.
//!
//! Claude Code prints the session id in its first stream-json event, the
//! `{"type":"system","subtype":"init"}` line, before it does any work. A
//! consumer that attributes work to sessions, and finds a transcript by its
//! id, needs that id most for the turns that never finished: one rhei killed
//! on its `agent_timeout`, one that crashed, one a provider limit cut off.
//! Each case below is a wrapped Claude Code that prints its init line and then
//! ends a different way. agent-grounds/rhei#864.
// §FS-rhei-cost-accounting.3.4 §FS-rhei-cost-accounting.3.4.2

use std::fs;

use super::agent_family_support::*;
use super::*;

/// The session the fake Claude Code opens in its init line.
const SESSION: &str = "0b5e5a1e-0864-4864-8864-00000000a001";

/// The session a closing result names when it differs from the init line.
const RESULT_SESSION: &str = "0b5e5a1e-0864-4864-8864-00000000b002";

/// How long the timeout case's state lets the agent work before rhei kills it.
/// Long enough for the fixture to start and print its first line on a loaded
/// runner; the fixture itself would sleep far past it.
const AGENT_TIMEOUT: &str = "5s";

/// A fake Claude Code that answers rhei's version probe, prints the init line
/// naming `SESSION`, and then does what `then` says.
fn fake_claude(then: &str) -> String {
    format!(
        r#"import json

# A family profile's version probe asks `<command> --version`. §FS-rhei-evidence.7
if sys.argv[-1:] == ['--version']:
    print('fake-claude 0.0.0')
    raise SystemExit(0)
print(json.dumps({{'type': 'system', 'subtype': 'init', 'session_id': '{SESSION}',
                  'model': 'claude-opus-5', 'tools': []}}), flush=True)
print(json.dumps({{'type': 'assistant', 'session_id': '{SESSION}',
                  'message': {{'content': [{{'type': 'text', 'text': 'Working.'}}]}}}}), flush=True)
{then}
"#
    )
}

/// The closing event of a turn that finished, naming `session`.
fn result_event(session: &str) -> String {
    format!(
        r#"print(json.dumps({{'type': 'result', 'subtype': 'success', 'is_error': False,
                  'session_id': '{session}', 'result': 'Done.',
                  'usage': {{'input_tokens': 10, 'cache_read_input_tokens': 0,
                            'cache_creation_input_tokens': 0, 'output_tokens': 5}}}}), flush=True)
result('## Result\n\nDone.\n')"#
    )
}

/// A workspace whose one agent is the wrapped fake Claude Code, run to its end.
fn run_fake_claude(prefix: &str, then: &str, agent_timeout: Option<&str>) -> WrappedWorkspace {
    let workspace = wrapped_workspace(
        prefix,
        &fake_claude(then),
        serde_json::json!({ "family": "claude-code" }),
        "anthropic",
        "claude-opus-5",
    );
    if let Some(timeout) = agent_timeout {
        // The state's own timeout wins over the profile's. §FS-rhei-agents.7.1
        let machine = fs::read_to_string(&workspace.machine).expect("read machine");
        let shortened = machine.replace("agent_timeout: 60s", &format!("agent_timeout: {timeout}"));
        assert_ne!(machine, shortened, "the wrapped machine names the timeout this test shortens");
        fs::write(&workspace.machine, shortened).expect("write machine");
    }
    // A timed-out or crashed agent leaves its ticket where it was, so the run's
    // exit status is not what is under test; its records are.
    run_cli("run", &workspace.plan, &workspace.machine, &["--no-tui", "--no-callbacks"]);
    workspace
}

/// The one spawn record the run wrote, which says how the agent ended.
/// §FS-rhei-agents.8.4
fn one_spawn(workspace: &WrappedWorkspace) -> serde_json::Value {
    let spawns = workspace.runtime_files("runtime/spawns", "json");
    assert_eq!(spawns.len(), 1, "expected one spawn record; got {spawns:?}");
    serde_json::from_str(&fs::read_to_string(&spawns[0]).expect("read spawn record"))
        .expect("spawn record parses")
}

/// The record's session, in exactly the shape a closing `result` has always
/// filled: an object with the id and no `store_path`.
fn assert_session(record: &serde_json::Value, session: &str, why: &str) {
    assert_eq!(
        record["cli_session"],
        serde_json::json!({ "id": session }),
        "{why}; the record was:\n{record:#}"
    );
}

/// The control: a turn that reaches its result records the session it names.
// §FS-rhei-cost-accounting.3.4
#[test]
fn a_claude_turn_that_reaches_its_result_records_its_session() {
    let workspace = run_fake_claude("cli-session-result", &result_event(SESSION), None);
    assert_eq!(one_spawn(&workspace)["ending"], "exited");
    let record = one_record(&workspace);
    assert_eq!(record["extraction_status"], "measured");
    assert_session(&record, SESSION, "a finished turn names its session");
}

/// The issue's own reproduction: rhei kills the agent on its `agent_timeout`
/// after the init line and before any result, and the record still names the
/// session the agent ran in.
// §FS-rhei-cost-accounting.3.4.2
#[test]
fn a_claude_turn_killed_on_its_timeout_records_the_session_its_init_line_named() {
    let workspace = run_fake_claude("cli-session-timeout", "time.sleep(600)", Some(AGENT_TIMEOUT));
    assert_eq!(one_spawn(&workspace)["ending"], "timed out");
    let record = one_record(&workspace);
    assert_eq!(record["extraction_status"], "no-usage-emitted", "no result was printed");
    assert_session(&record, SESSION, "the init line named the session before the kill");
}

/// A Claude Code that crashes after its init line, as one cut off by a limit
/// or a failure does, exits non-zero with no result; the record still names
/// the session.
// §FS-rhei-cost-accounting.3.4.2
#[test]
fn a_claude_turn_that_exits_without_a_result_records_the_session_its_init_line_named() {
    let workspace = run_fake_claude("cli-session-crash", "raise SystemExit(1)", None);
    let spawn = one_spawn(&workspace);
    assert_eq!(spawn["ending"], "exited");
    assert_eq!(spawn["code"], 1);
    let record = one_record(&workspace);
    assert_eq!(record["extraction_status"], "no-usage-emitted", "no result was printed");
    assert_session(&record, SESSION, "the init line named the session before the crash");
}

/// When the result names another session than the init line did, as a resumed
/// session could, the result wins: it names the session the turn ended in.
// §FS-rhei-cost-accounting.3.4.2
#[test]
fn a_claude_result_naming_another_session_than_its_init_line_wins() {
    let workspace = run_fake_claude("cli-session-disagree", &result_event(RESULT_SESSION), None);
    let record = one_record(&workspace);
    assert_eq!(record["extraction_status"], "measured");
    assert_session(&record, RESULT_SESSION, "the last session the agent announced wins");
}
