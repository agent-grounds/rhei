//! Issue #789: a visit whose attempt budget is spent is a `spent_visit_halt`
//! record on the run's JSON stream and a count-free `spent_visit` mark on
//! `rhei list --json`, beside a halt line that keeps its text byte for byte.
//! The proposal's section 5, run sequentially and in the worker pool.
// §FS-rhei-run-json.2.1 §FS-rhei-list.4.2 §FS-rhei-list.3.1 §FS-rhei-agents.3.2.3 §FS-rhei-run.5.1.1

use super::budget_support::{agent_defaults, home_for, write_machine_settings};
use super::spent_visit_halt_support::*;
use super::*;
use serde_json::{json, Value};

/// `plan.1` is spawned with one attempt and its agent exits 0 without the
/// output, so one run spends the visit. `plan.2` waits behind it, untouched.
/// Separate ticket files and a concurrent state keep `--parallel 2` in the
/// worker pool rather than its sequential fallback (§FS-rhei-run.2.5).
const MACHINE: &str = r#"name: spent-visit
version: 1
states:
  work:
    initial: true
    concurrent: true
    description: Deliver
    agent: mock
    attempts: 1
    outputs:
      - name: delivery
        path: runtime/exports/{task_id}/delivery.md
  done: { description: Finished, final: true }
  cancelled: { description: Dropped, final: true }
transitions:
  - { from: work, to: done, description: Delivered }
  - { from: "*", to: cancelled, description: Dropped }
"#;

const REMEDY: &str = "rhei retry plan.1";

struct World {
    _temp: TestDir,
    dir: PathBuf,
}

impl World {
    fn new() -> Self {
        let temp = unique_temp_dir("rhei-789-spent-visit");
        let dir = temp.join("plan");
        fs::create_dir_all(dir.join("tasks")).unwrap();
        write_fixture_file(&dir, "index.rhei.md", "# Rhei: Spent visit\n");
        write_fixture_file(&dir, "tasks/1.md", "### Task 1: Deliver\n**State:** work\n");
        write_fixture_file(
            &dir,
            "tasks/2.md",
            "### Task 2: Follow\n**State:** work\n**Prior:** plan.1\n",
        );
        write_fixture_file(&dir, "states.yaml", MACHINE);
        // The result is written so the halt owes the declared output alone.
        let agent = write_python_agent(
            &temp,
            "agent.py",
            r#"root = pathlib.Path(env('RHEI_ROOT'))
task = env('RHEI_TASK_ID')
append(root / 'runtime' / 'spawns.log', task + '\n')
write(root / 'runtime' / 'results' / (task + '.md'), 'tried\n')
"#,
        );
        write_machine_settings(&dir, &agent_defaults(&agent, ""));
        Self { _temp: temp, dir }
    }

    fn cli(&self, args: &[&str]) -> CliRun {
        let mut command = rhei_command(home_for(&self.dir));
        CliRun::from(
            &command
                .current_dir(&self.dir)
                .env("GIT_CEILING_DIRECTORIES", &self.dir)
                .args(["--state-machine", "states.yaml"])
                .args(args)
                .output()
                .unwrap(),
        )
    }

    fn run(&self, parallel: bool) -> (CliRun, Vec<Value>) {
        let mut args = vec!["run", ".", "--json", "--no-callbacks", "--no-dashboard"];
        if parallel {
            args.extend(["--parallel", "2"]);
        }
        let out = self.cli(&args);
        assert_eq!(
            out.status.code(),
            Some(1),
            "the run must halt:\n{}\n{}",
            out.stdout,
            out.stderr
        );
        let records = records_in(&out.stdout);
        (out, records)
    }

    fn list(&self, args: &[&str]) -> String {
        let out = self.cli(&[&["list", "."][..], args].concat());
        assert_success(&out);
        out.stdout
    }

    fn spawns(&self) -> usize {
        fs::read_to_string(self.dir.join("runtime/spawns.log")).unwrap_or_default().lines().count()
    }
}

/// The halt line as it is printed today, which scripts match. §FS-rhei-retry.3
fn halt_text(owed: &[String]) -> String {
    format!(
        "  halting Task plan.1 in state 'work': 1 attempts spent on this visit and the completion \
         condition is still unmet: {}. The ticket stays in 'work'. To give this visit 1 more \
         attempts, run: rhei retry plan.1.",
        owed.join(", ")
    )
}

/// What the halting run owes, as its `task_outputs_missing` record names it.
fn owed_by(records: &[Value]) -> Vec<String> {
    let missing: Vec<&Value> = records
        .iter()
        .filter(|record| record["event"] == "task_outputs_missing" && record["task"] == "plan.1")
        .collect();
    assert_eq!(missing.len(), 1, "one exit without its output:\n{}", digest(records));
    let owed: Vec<String> = serde_json::from_value(missing[0]["entries"].clone()).unwrap();
    assert!(
        owed.len() == 1 && owed[0].starts_with("delivery (") && owed[0].ends_with("delivery.md)"),
        "the halt owes the declared output alone: {owed:?}"
    );
    owed
}

/// The halt line is printed once and keeps its text. §FS-rhei-retry.3
fn assert_halt_line(records: &[Value], owed: &[String], run: &str) -> u64 {
    let halts = halt_lines(records, "plan.1");
    assert_eq!(halts.len(), 1, "{run}: one halt line:\n{}", digest(records));
    assert_eq!(halts[0]["text"], halt_text(owed), "{run}: the halt line moved");
    halts[0]["seq"].as_u64().unwrap()
}

/// Exactly one record, right after the halt line, carrying every field and no
/// other. §FS-rhei-run-json.2.1
fn assert_one_record(records: &[Value], owed: &[String], halt_seq: u64, run: &str) {
    let found = spent_records(records, "plan.1");
    assert_eq!(found.len(), 1, "{run}: exactly one `{RECORD}`:\n{}", digest(records));
    let expected = json!({
        "task": "plan.1",
        "state": "work",
        "reason_code": "attempts_spent",
        "hold": "unmet",
        "spent": 1,
        "allowance": 1,
        "owed": owed,
        "remedy": REMEDY,
        "identity": null,
    });
    assert_eq!(payload(found[0]), expected, "{run}: the record's fields");
    let seq = found[0]["seq"].as_u64().expect("a structural record carries seq");
    assert_eq!(seq, halt_seq + 1, "{run}: the record comes right after the halt line");
}

fn spent_visit_is_a_record_and_a_mark(parallel: bool) {
    let world = World::new();
    // 1. Before the run: the baseline listing.
    let baseline_json = world.list(&["--json"]);
    let baseline_text = world.list(&[]);
    let baseline = rows(&baseline_json);
    assert!(!any_marked(&baseline), "nothing is marked before any run: {baseline_json}");

    // 2. The halting run.
    let (_, halting) = world.run(parallel);
    assert_eq!(world.spawns(), 1, "one attempt spends the visit:\n{}", digest(&halting));
    let spawned = halting
        .iter()
        .filter_map(|record| record["text"].as_str())
        .find(|text| text.contains("Spawning agent 'mock' for Task plan.1"))
        .unwrap_or_else(|| panic!("no spawn of plan.1:\n{}", digest(&halting)));
    assert_eq!(spawned.ends_with("(parallel)"), parallel, "wrong spawn path: {spawned}");
    let owed = owed_by(&halting);
    let halt_seq = assert_halt_line(&halting, &owed, "halting run");
    assert_one_record(&halting, &owed, halt_seq, "halting run");

    // 3. The halted row is its baseline plus the mark; nothing else moves.
    let listed = rows(&world.list(&["--json"]));
    assert_eq!(row(&listed, "plan.1"), &marked(row(&baseline, "plan.1"), REMEDY));
    assert_eq!(row(&listed, "plan.2"), row(&baseline, "plan.2"), "the other row is untouched");
    assert_eq!(listed.len(), baseline.len());
    assert_eq!(world.list(&[]), baseline_text, "the text listing is untouched");
    let ready = rows(&world.list(&["--ready", "--json"]));
    assert_eq!(ready, vec![marked(row(&baseline, "plan.1"), REMEDY)], "a ready row may be marked");

    // 4. A later run declines the visit at its spawn site and says so once.
    let (_, declined) = world.run(parallel);
    assert_eq!(world.spawns(), 1, "a spent visit is not spawned again");
    assert!(
        !declined
            .iter()
            .any(|record| record["event"] == "slot_assigned" && record["task"] == "plan.1"),
        "no slot for a declined visit:\n{}",
        digest(&declined)
    );
    let halt_seq = assert_halt_line(&declined, &owed, "declining run");
    assert_one_record(&declined, &owed, halt_seq, "declining run");

    // 5. A grant ends the halt, and the listing is what it was.
    assert_success(&world.cli(&["retry", "plan.1"]));
    assert_eq!(world.list(&["--json"]), baseline_json, "the mark goes away after `rhei retry`");
}

#[test]
#[ignore = "red until #789: a spent visit writes no spent_visit_halt and no spent_visit mark; implement removes this"]
fn spent_visit_is_a_record_and_a_mark_sequentially() {
    spent_visit_is_a_record_and_a_mark(false);
}

#[test]
#[ignore = "red until #789: a spent visit writes no spent_visit_halt and no spent_visit mark; implement removes this"]
fn spent_visit_is_a_record_and_a_mark_in_the_worker_pool() {
    spent_visit_is_a_record_and_a_mark(true);
}

/// Guard: the halt line keeps its text byte for byte at both moments that print
/// it, sequentially and pooled, whatever the record beside it does. Scripts
/// match it (§FS-rhei-retry.3). It passes today, and must still pass after.
#[test]
fn spent_visit_halt_line_keeps_its_text_at_the_halt_and_the_spawn_site() {
    for parallel in [false, true] {
        let world = World::new();
        let (_, halting) = world.run(parallel);
        let owed = owed_by(&halting);
        assert_halt_line(&halting, &owed, "halting run");
        let (_, declined) = world.run(parallel);
        assert_halt_line(&declined, &owed, "declining run");
    }
}

/// Guard: a project no run has touched has no spawn record, so no row is
/// marked, and listing it creates nothing under `runtime/`. §FS-rhei-list.4.2
#[test]
fn a_project_with_no_runtime_carries_no_mark() {
    let world = World::new();
    for args in [&["--json"][..], &["--ready", "--json"], &["--blocked", "--json"]] {
        assert!(!any_marked(&rows(&world.list(args))), "{args:?}");
    }
    assert!(!world.dir.join("runtime").exists(), "the listing created runtime/");
}

/// Guard: a spent visit's ticket moved to a terminal state is a new visit and a
/// terminal row, and neither carries the mark. §FS-rhei-list.4.2
#[test]
fn a_terminal_row_never_carries_the_mark() {
    let world = World::new();
    world.run(false);
    let moved = world.cli(&["transition", "plan.1", "--from", "work", "--to", "cancelled"]);
    assert_success(&moved);
    let terminal = rows(&world.list(&["--terminal", "--json"]));
    assert_eq!(row(&terminal, "plan.1")["state"], "cancelled");
    assert!(!any_marked(&terminal), "a terminal row is marked: {terminal:?}");
    assert!(!any_marked(&rows(&world.list(&["--json"]))));
}
