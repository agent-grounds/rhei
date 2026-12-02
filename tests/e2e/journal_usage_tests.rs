//! Black-box proof that the transition journal writes one `usage` line per
//! invocation, so counting its lines and summing their `cost=` agrees with what
//! the run's own accounting says. §FS-rhei-run-tui.1.7 §FS-rhei-cost-accounting.7.1
//!
//! The fixture is the one agent-grounds/rhei#776 was filed with. Three tickets
//! each make one measured invocation and one unmeasured one. The measured agent
//! is a `claude-code`-family agent that prints a stream-json `result` event, the
//! one line the Claude extractor measures, so the run streams a report for it
//! before the final one. The unmeasured agent is the same agent without that
//! event: the control, which always had exactly one line. A fixture price book
//! prices each measured invocation at whole cents, so the run report's
//! two-decimal figure is exact and the built-in book's rates do not matter.
//! Foreground runs are portable; detached ones are Unix-only.
//! §REQ-cross-platform.3

use std::fs;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::time::Duration;

use super::accounting_support::last_run_id;
#[cfg(unix)]
use super::headless_support::wait_until;
use super::headless_support::Workspace;
use super::journal_usage_support::{journal_usage_lines, repeated_invocations, JournalUsageLine};
use super::{fixture_command, stderr, stdout, write_python_agent};

const MACHINE: &str = r#"name: usage-journal
version: 1
states:
  measured:
    initial: true
    target: cld:anthropic:claude-sonnet-4-6
  unmeasured:
    target: cldu:anthropic:claude-sonnet-4-6
  done:
    final: true
transitions:
  - from: measured
    to: unmeasured
  - from: unmeasured
    to: done
"#;

const PLAN: &str = r#"# Rhei: Usage journal

## Tasks

### Task 1: First
**State:** measured

### Task 2: Second
**State:** measured

### Task 3: Third
**State:** measured
"#;

const TASKS: usize = 3;
/// One measured and one unmeasured invocation per ticket.
const INVOCATIONS: usize = 2 * TASKS;

/// What the fixture book prices one measured invocation at: 12k uncached input,
/// 150k cache reads, 20k cache writes and 4k output tokens come to 60k + 60k +
/// 60k + 70k micro-USD. §FS-rhei-cost-accounting.5
const MEASURED_COST: &str = "0.250000";
const RUN_COST_MICRO: u64 = 750_000;
const RUN_COST: &str = "$0.75";

/// Claude Code under `--output-format stream-json`: an init event, one assistant
/// turn, and the `result` event carrying the invocation's usage.
/// §FS-rhei-cost-accounting.4
const MEASURED_AGENT: &str = r#"import json
session = '0f3c1a52-6b1e-4c1d-9a5e-2d7f8e9a0b11'
usage = {
    'input_tokens': 12000,
    'cache_creation_input_tokens': 20000,
    'cache_read_input_tokens': 150000,
    'output_tokens': 4000,
}
model_usage = {'claude-sonnet-4-6': {
    'inputTokens': 12000,
    'cacheReadInputTokens': 150000,
    'cacheCreationInputTokens': 20000,
    'outputTokens': 4000,
}}
result('## Result\n\nMeasured agent finished.\n')
print(json.dumps({'type': 'system', 'subtype': 'init', 'session_id': session,
                  'model': 'claude-sonnet-4-6', 'tools': []}), flush=True)
print(json.dumps({'type': 'assistant', 'session_id': session, 'message': {
    'id': 'msg_01', 'model': 'claude-sonnet-4-6', 'role': 'assistant', 'type': 'message',
    'content': [{'type': 'text', 'text': 'Done.'}], 'usage': usage}}), flush=True)
print(json.dumps({'type': 'result', 'subtype': 'success', 'is_error': False,
                  'duration_ms': 4200, 'num_turns': 1, 'result': 'Done.',
                  'session_id': session, 'total_cost_usd': 0.216, 'usage': usage,
                  'modelUsage': model_usage}), flush=True)
"#;

/// The same agent with no `result` event, so nothing is measured.
const UNMEASURED_AGENT: &str = r#"import json
result('## Result\n\nUnmeasured agent finished.\n')
print(json.dumps({'type': 'assistant', 'session_id': '5a1b2c3d-0000-4000-8000-000000000002',
                  'message': {'id': 'msg_02', 'model': 'claude-sonnet-4-6',
                              'role': 'assistant', 'type': 'message',
                              'content': [{'type': 'text', 'text': 'Done.'}]}}), flush=True)
"#;

fn write_price_book(root: &Path) -> PathBuf {
    let path = root.join("journal-prices.json");
    let book = serde_json::json!({
        "schema": "rhei.accounting.prices.v1",
        "price_book_id": "fixture-journal-usage",
        "currency": "USD",
        "entries": [{
            "provider": "anthropic",
            "model": "claude-sonnet-4-6",
            "effective_at": "2026-09-01T00:00:00Z",
            "unit": "1m_tokens",
            "input_total_micro": 5_000_000,
            "input_cached_read_micro": 400_000,
            "input_cache_write_micro": 3_000_000,
            "output_total_micro": 17_500_000
        }]
    });
    fs::write(&path, serde_json::to_string_pretty(&book).expect("serialize book")).expect("book");
    path
}

/// The filed fixture in an isolated workspace, its own `HOME` included, with
/// the price book named by `defaults.prices` so a detached run uses it too.
/// §REQ-test-isolation.2 §FS-rhei-agents.1.1.1
fn usage_journal_workspace(prefix: &str) -> Workspace {
    let ws = Workspace::new(prefix, 0);
    fs::write(ws.plan(), PLAN).expect("plan");
    fs::write(ws.machine(), MACHINE).expect("machine");
    let agent = |name: &str, body: &str| -> serde_json::Value {
        let script = write_python_agent(&ws.root, name, body);
        serde_json::from_str(&fixture_command(&script)).expect("command is a JSON array")
    };
    let settings = serde_json::json!({
        "defaults": { "prices": write_price_book(&ws.root).display().to_string() },
        "agents": {
            "cld": { "family": "claude-code", "command": agent("measured.py", MEASURED_AGENT),
                     "stdin_prompt": true, "timeout": "60s" },
            "cldu": { "family": "claude-code", "command": agent("unmeasured.py", UNMEASURED_AGENT),
                      "stdin_prompt": true, "timeout": "60s" }
        }
    });
    let settings_dir = ws.root.join(".agent-grounds/rhei");
    fs::create_dir_all(&settings_dir).expect("settings directory");
    fs::write(settings_dir.join("settings.json"), settings.to_string()).expect("settings");
    ws
}

fn assert_every_ticket_done(ws: &Workspace) {
    let plan = fs::read_to_string(ws.plan()).expect("plan is readable");
    assert_eq!(
        plan.matches("**State:** done").count(),
        TASKS,
        "the fixture ran as designed:\n{plan}"
    );
}

fn listing(lines: &[JournalUsageLine]) -> String {
    lines.iter().flat_map(|line| ["  ", line.line.as_str(), "\n"]).collect()
}

/// What `rhei cost --run` reports for one run, as JSON. §FS-rhei-cost-accounting.8
fn cost_of_run(ws: &Workspace, run_id: &str) -> serde_json::Value {
    let plan = ws.plan().display().to_string();
    let out = ws.rhei(&["cost", &plan, "--run", run_id, "--json"]);
    assert!(out.status.success(), "rhei cost --run failed:\n{}", stderr(&out));
    serde_json::from_str(&stdout(&out)).expect("rhei cost --json emits JSON")
}

/// Count and sum one run's journal lines and hold them to that run's own
/// figures, as `rhei cost --run --json` and `runtime/run-report.md` give them.
///
/// The repeated-invocation assertion is first because it is the one #776
/// fails: each measured invocation had a second line, identical to the first
/// but for the timestamp, which no field on either could tell apart.
/// §FS-rhei-run-tui.1.7 §FS-rhei-cost-accounting.7.1
fn assert_journal_reconciles_with_the_run(ws: &Workspace, run_id: &str) {
    let lines = journal_usage_lines(&ws.root);
    let repeated = repeated_invocations(&lines);
    assert!(
        repeated.is_empty(),
        "each invocation has one usage line, and these have more: {repeated:#?}\n\
         usage lines:\n{}",
        listing(&lines)
    );

    let this_run = format!("::run-{run_id}::");
    for line in &lines {
        assert!(
            line.invocation.starts_with(&format!("{}::", line.task))
                && line.invocation.contains(&this_run),
            "each line names its own ticket and this run: {:?}",
            line.line
        );
    }

    // The run's own figures, `run(id)`, are what its journal lines reconcile with.
    // §FS-rhei-cost-accounting.6
    let by_run = cost_of_run(ws, run_id);
    let run_figures = &by_run["summary"];
    assert_eq!(run_figures["invocation_count"], INVOCATIONS as u64, "cost --run: {run_figures:#}");
    assert_eq!(run_figures["priced_cost_micro"], RUN_COST_MICRO, "cost --run: {run_figures:#}");
    let report = fs::read_to_string(ws.root.join("runtime/run-report.md")).expect("run report");
    assert!(report.contains(&format!("| cost | {RUN_COST} |")), "run report:\n{report}");
    assert!(
        report.contains(&format!("| agent invocations | {INVOCATIONS} |")),
        "run report:\n{report}"
    );
    // summary.json is `workspace_total`, the workspace's lifetime, not this run.
    // It equals `run(id)` here only because this workspace has held one run.
    let summary: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(ws.root.join("runtime/accounting/summary.json")).expect("summary"),
    )
    .expect("summary.json parses");
    for figure in ["invocation_count", "priced_cost_micro"] {
        assert_eq!(
            summary["summary"][figure], run_figures[figure],
            "on a workspace that has held one run, summary.json's lifetime {figure} \
             equals the run's: {:#}",
            summary["summary"]
        );
    }

    assert_eq!(
        lines.len(),
        INVOCATIONS,
        "counting the journal counts the run's invocations:\n{}",
        listing(&lines)
    );
    let summed: u64 = lines.iter().filter_map(JournalUsageLine::cost_micro).sum();
    assert_eq!(
        summed,
        RUN_COST_MICRO,
        "summing the journal's numeric cost= gives the run's priced cost:\n{}",
        listing(&lines)
    );

    // Each kind of invocation keeps its own line. Neither takes stdout's
    // priced-only rule. §FS-rhei-cost-accounting.7.1
    for (agent, cost, coverage) in
        [("cld", MEASURED_COST, "Complete"), ("cldu", "unpriced", "None")]
    {
        let mine: Vec<&JournalUsageLine> =
            lines.iter().filter(|line| line.agent == agent).collect();
        assert_eq!(mine.len(), TASKS, "one {agent} line per ticket:\n{}", listing(&lines));
        assert!(
            mine.iter().all(|line| line.cost == cost && line.coverage == coverage),
            "{agent} lines read cost={cost} coverage={coverage}:\n{}",
            listing(&lines)
        );
    }
}

/// A foreground line-oriented run, the frontend the issue saw print the same
/// lines. §FS-rhei-run-tui.1.7 §FS-rhei-cost-accounting.7.1
#[test]
fn a_foreground_runs_journal_counts_and_sums_to_its_accounting() {
    let ws = usage_journal_workspace("journal-usage-foreground");

    let out = ws.run(&["--no-tui", "--no-dashboard"]);

    assert!(
        out.status.success(),
        "rhei run --no-tui failed:\nstdout: {}\nstderr: {}",
        stdout(&out),
        stderr(&out)
    );
    assert_every_ticket_done(&ws);
    assert_journal_reconciles_with_the_run(&ws, &last_run_id(&ws.root));
}

/// A detached run, the mode the issue was filed from. Unix-only, because
/// `--headless` needs a POSIX session to detach into. §FS-rhei-run-headless.1.3
// §FS-rhei-run-tui.1.7 §FS-rhei-cost-accounting.7.1
#[cfg(unix)]
#[test]
fn a_headless_runs_journal_counts_and_sums_to_its_accounting() {
    let ws = usage_journal_workspace("journal-usage-headless");

    let run_id = ws.launch_headless();
    wait_until("the detached run to finish", Duration::from_secs(60), || {
        ws.descriptor().is_some_and(|descriptor| descriptor["status"] == "finished")
    });

    let descriptor = ws.descriptor().expect("descriptor");
    assert_eq!(descriptor["exit_code"], 0, "the detached run succeeded: {descriptor:#}");
    assert_every_ticket_done(&ws);
    assert_journal_reconciles_with_the_run(&ws, &run_id);
}
