//! Issue #789: the two runs that write no `spent_visit_halt` over a visit whose
//! attempts are spent. A dry run halts nothing, and the callback mode spawns
//! nothing and has no attempt budget, so neither reaches a halt naming
//! `rhei retry`. Named apart from the contract's `spent_visit_halt_` scenarios.
// §FS-rhei-run-json.2.1 §FS-rhei-run-json.4

use super::budget_support::{agent_defaults, home_for, write_machine_settings};
use super::spent_visit_halt_support::{digest, records_in, spent_records, RECORD};
use super::*;
use serde_json::Value;

/// One attempt a visit, and an agent that exits 0 without its output.
const MACHINE: &str = r#"name: spent-visit-quiet
version: 1
states:
  work:
    initial: true
    description: Deliver
    agent: mock
    attempts: 1
    outputs:
      - name: delivery
        path: runtime/exports/{task_id}/delivery.md
  done: { description: Finished, final: true }
transitions:
  - { from: work, to: done, description: Delivered }
"#;

/// `rhei run plan.rhei.md --json` with `extra`, its stdout read as records.
fn run(dir: &Path, extra: &[&str]) -> Vec<Value> {
    let mut command = rhei_command(home_for(dir));
    let out = CliRun::from(
        &command
            .current_dir(dir)
            .env("GIT_CEILING_DIRECTORIES", dir)
            .args(["--state-machine", "states.yaml", "run", "plan.rhei.md", "--json"])
            .args(["--no-callbacks", "--no-dashboard"])
            .args(extra)
            .output()
            .unwrap(),
    );
    records_in(&out.stdout)
}

/// A plan whose one ticket a first run has spent, recording it as it did.
fn spent_plan(prefix: &str) -> (TestDir, PathBuf) {
    let temp = unique_temp_dir(prefix);
    let dir = temp.join("plan");
    fs::create_dir_all(&dir).unwrap();
    let plan = "# Rhei: Quiet\n\n## Tasks\n\n### Task 1: Deliver\n**State:** work\n";
    write_fixture_file(&dir, "plan.rhei.md", plan);
    write_fixture_file(&dir, "states.yaml", MACHINE);
    let agent = write_python_agent(
        &temp,
        "agent.py",
        r#"root = pathlib.Path(env('RHEI_ROOT'))
write(root / 'runtime' / 'results' / (env('RHEI_TASK_ID') + '.md'), 'tried\n')
"#,
    );
    write_machine_settings(&dir, &agent_defaults(&agent, ""));
    let halting = run(&dir, &[]);
    let found = spent_records(&halting, "plan.1");
    assert_eq!(found.len(), 1, "the halting run records its halt:\n{}", digest(&halting));
    (temp, dir)
}

/// No record of any ticket on a stream.
fn assert_no_record(records: &[Value], run: &str) {
    assert!(
        !records.iter().any(|record| record["event"] == RECORD),
        "{run} wrote a `{RECORD}`:\n{}",
        digest(records)
    );
}

/// A dry run previews the plan and halts nothing, so it writes no record of
/// the visit a run would decline. §FS-rhei-run-json.4
#[test]
fn a_dry_run_over_a_spent_visit_writes_no_record_of_it() {
    let (_temp, dir) = spent_plan("rhei-789-quiet-dry");
    assert_no_record(&run(&dir, &["--dry-run"]), "the dry run");
}

/// The callback mode spawns nothing and has no attempt budget, so it never
/// prints a halt naming `rhei retry`, and never writes its record, on its
/// stream or in its event log. §FS-rhei-run-json.2.1
#[test]
fn the_callback_mode_over_a_spent_visit_writes_no_record_of_it() {
    let (_temp, dir) = spent_plan("rhei-789-quiet-callback");
    assert_no_record(&run(&dir, &["--no-agent", "--no-program"]), "the callback run");
    let log = fs::read_to_string(dir.join("runtime/events.jsonl")).unwrap_or_default();
    assert_no_record(&records_in(&log), "the callback run's event log");
}
