//! `rhei schedule` projects a plan's whole schedule read-only under a written
//! outcome policy (§FS-rhei-schedule), while `rhei run --dry-run` stays the one
//! pass it is (§FS-rhei-run.4). The projection's tests are red until #788 lands
//! the command; the dry-run regression passes today and must keep passing.

use std::path::PathBuf;

use super::schedule_support::*;
use super::*;

/// `examples/subtree-supervision`, copied to a private scratch directory.
fn subtree_supervision() -> (TestDir, PathBuf) {
    let dir = unique_scratchpad_dir("schedule-subtree-supervision");
    let workspace = dir.join("subtree-supervision");
    copy_dir_recursive(&repo_root().join("examples/subtree-supervision"), &workspace);
    (dir, workspace)
}

const CHAIN_MACHINE: &str = r#"name: schedule-chain
version: 1
states:
  review:
    initial: true
    description: Review.
    agent: sentinel
  fix:
    description: Fix.
    agent: sentinel
  completed:
    description: Done.
    final: true
  cancelled:
    description: Dropped.
    final: true
transitions:
  - from: review
    to: completed
  - from: fix
    to: completed
  - from: "*"
    to: cancelled
"#;

const WORK_MACHINE: &str = r#"name: schedule-work
version: 1
states:
  work:
    initial: true
    description: Work.
    agent: sentinel
    concurrent: true
  completed:
    description: Done.
    final: true
  cancelled:
    description: Dropped.
    final: true
transitions:
  - from: work
    to: completed
  - from: "*"
    to: cancelled
"#;

/// The nine invocations the example's README lists, in its order, each line
/// marked assumed, under the printed policy. §FS-rhei-schedule.1 §FS-rhei-schedule.3
#[test]
#[ignore = "red until #788: rhei schedule projects the nine invocations of subtree-supervision; implement removes this"]
fn schedule_projects_the_nine_invocations_of_subtree_supervision() {
    let (_dir, workspace) = subtree_supervision();
    let result =
        run_cli("schedule", &workspace, &workspace.join("states.yaml"), &["--parallel", "4"]);
    assert_eq!(
        result.status.code(),
        Some(0),
        "stdout:\n{}\nstderr:\n{}",
        result.stdout,
        result.stderr
    );

    // §FS-rhei-schedule.2: the header states the policy, including the agent's edge.
    assert!(
        result.stdout.starts_with("Assumed policy:"),
        "policy header first:\n{}",
        result.stdout
    );
    assert!(
        result.stdout.contains("the edge the engine selects on a clean exit"),
        "the header says which edge an agent takes:\n{}",
        result.stdout
    );

    let order: Vec<(String, String)> =
        steps(&result.stdout).into_iter().map(|step| (step.task, step.state)).collect();
    let expected: Vec<(String, String)> = [
        ("1", "supervising"),
        ("1.1", "review"),
        ("1", "supervising"),
        ("1.2", "fix"),
        ("1", "supervising"),
        ("1.3", "review"),
        ("1", "supervising"),
        ("1.4", "fix"),
        ("1", "supervising"),
    ]
    .iter()
    .map(|(id, state)| (format!("subtree-supervision.{id}"), (*state).to_string()))
    .collect();
    assert_eq!(order, expected, "the supervisor between its children:\n{}", result.stdout);

    for step in steps(&result.stdout) {
        assert_eq!(step.kind, "agent", "{}", step.line);
        assert_eq!(step.worker, "mock", "{}", step.line);
        if step.state != "supervising" {
            assert!(step.line.contains("checkpoint holds subtree"), "{}", step.line);
        }
    }
    let lines: Vec<&str> = result.stdout.lines().collect();
    assert!(
        lines.iter().any(|line| line.ends_with("-> release")),
        "a supervisor visit releases:\n{}",
        result.stdout
    );

    // §FS-rhei-schedule.4 and the unmodelled-steering count of §FS-rhei-schedule.2.
    let closing = closing(&result.stdout);
    assert!(closing.starts_with("(assumed) 9 invocations; complete; no gate reached"), "{closing}");
    assert!(closing.contains("5 supervisor visits"), "{closing}");
    // §FS-rhei-schedule.5: nothing ran.
    assert!(!workspace.join("runtime/logs/subtree-supervision.log").exists());
}

/// The dry run stays one pass, with its output and exit status, beside the new
/// projection. Green today. §FS-rhei-run.4 §FS-rhei-supervision.3.6
#[test]
fn dry_run_of_subtree_supervision_stays_one_pass() {
    let (_dir, workspace) = subtree_supervision();
    let result =
        run_cli("run", &workspace, &workspace.join("states.yaml"), &["--dry-run", "--no-tui"]);
    assert_success(&result);
    let out = &result.stdout;
    assert!(out.contains("Pass 1: 1 ready, 0 terminal, 5 total."), "{out}");
    assert!(!out.contains("Pass 2"), "the dry run is one pass:\n{out}");
    assert_eq!(out.matches("Would spawn:").count(), 1, "{out}");
    assert!(out.contains("4 ticket(s) held by supervisor Task subtree-supervision.1"), "{out}");
    assert!(
        out.contains("Would spawn: agent 'mock' for Task subtree-supervision.1 [supervising]"),
        "{out}"
    );
    assert!(
        out.contains(
            "would transition: Task subtree-supervision.1  supervising -> supervising (release)"
        ),
        "{out}"
    );
    assert!(out.trim_end().ends_with("Dry run complete - no agents were spawned."), "{out}");
    assert!(!out.contains("(assumed)"), "the dry run predicts; it never assumes:\n{out}");
    assert!(!workspace.join("runtime/logs/subtree-supervision.log").exists());
}

/// A plain `**Prior:**` chain projects both tickets, not just the first.
/// §FS-rhei-schedule.3
#[test]
#[ignore = "red until #788: rhei schedule projects the second ticket of a Prior chain; implement removes this"]
fn schedule_projects_both_tickets_of_a_prior_chain() {
    let fixture = ScheduleFixture::new(
        "schedule-chain",
        CHAIN_MACHINE,
        &[
            "### Task 1: Review\n**State:** review\n",
            "### Task 2: Fix\n**State:** fix\n**Prior:** Task 1\n",
        ],
    );
    let result = fixture.schedule(&[]);
    assert_eq!(
        result.status.code(),
        Some(0),
        "stdout:\n{}\nstderr:\n{}",
        result.stdout,
        result.stderr
    );
    let order: Vec<(String, String)> =
        steps(&result.stdout).into_iter().map(|step| (step.task, step.state)).collect();
    assert_eq!(
        order,
        vec![("ws.1".to_string(), "review".to_string()), ("ws.2".to_string(), "fix".to_string())],
        "{}",
        result.stdout
    );
    assert!(steps(&result.stdout)[0].line.contains("-> completed"), "{}", result.stdout);
    let closing = closing(&result.stdout);
    assert!(closing.starts_with("(assumed) 2 invocations; complete; no gate reached"), "{closing}");
    assert!(!fixture.sentinel_ran(), "no agent was started");
}

const THREE_INDEPENDENT: &[&str] = &[
    "### Task 1: One\n**State:** work\n",
    "### Task 2: Two\n**State:** work\n",
    "### Task 3: Three\n**State:** work\n",
];

/// Three independent tickets: one at a time under `--parallel 1`, admitted
/// together and running alongside each other under `--parallel 4`.
/// §FS-rhei-schedule.3
#[test]
#[ignore = "red until #788: rhei schedule shows --parallel admission batches; implement removes this"]
fn schedule_admits_independent_tickets_by_parallel() {
    let fixture = ScheduleFixture::new("schedule-parallel", WORK_MACHINE, THREE_INDEPENDENT);

    let serial = fixture.schedule(&["--parallel", "1"]);
    assert_eq!(
        serial.status.code(),
        Some(0),
        "stdout:\n{}\nstderr:\n{}",
        serial.stdout,
        serial.stderr
    );
    assert_eq!(steps(&serial.stdout).len(), 3, "{}", serial.stdout);
    assert_eq!(batches(&serial.stdout).len(), 3, "one admission per ticket:\n{}", serial.stdout);
    assert!(!serial.stdout.contains("alongside"), "nothing overlaps:\n{}", serial.stdout);

    let wide = fixture.schedule(&["--parallel", "4"]);
    assert_eq!(wide.status.code(), Some(0), "stdout:\n{}\nstderr:\n{}", wide.stdout, wide.stderr);
    assert_eq!(steps(&wide.stdout).len(), 3, "{}", wide.stdout);
    let first = batches(&wide.stdout).into_iter().next().expect("an admission line");
    let admitted = first.split("admitted").nth(1).expect("the batch names what it admitted");
    for id in ["ws.1", "ws.2", "ws.3"] {
        assert!(admitted.contains(id), "all three admitted together: {first}");
    }
    assert!(wide.stdout.contains("alongside"), "they overlap:\n{}", wide.stdout);
    assert!(!fixture.sentinel_ran(), "no agent was started");
}

/// A gate ends the projection, exit 0, naming where the plan waits on a person;
/// the ticket behind it is never projected. §FS-rhei-schedule.4
#[test]
#[ignore = "red until #788: rhei schedule stops at a reached gate; implement removes this"]
fn schedule_stops_at_a_reached_gate() {
    let machine = r#"name: schedule-gate
version: 1
states:
  draft:
    initial: true
    description: Draft.
    agent: sentinel
  approve:
    description: A person approves.
    gating: true
  completed:
    description: Done.
    final: true
  cancelled:
    description: Dropped.
    final: true
transitions:
  - from: draft
    to: approve
  - from: approve
    to: completed
  - from: "*"
    to: cancelled
"#;
    let fixture = ScheduleFixture::new(
        "schedule-gate",
        machine,
        &[
            "### Task 1: Draft\n**State:** draft\n",
            "### Task 2: Next\n**State:** draft\n**Prior:** Task 1\n",
        ],
    );
    let result = fixture.schedule(&[]);
    assert_eq!(
        result.status.code(),
        Some(0),
        "stdout:\n{}\nstderr:\n{}",
        result.stdout,
        result.stderr
    );
    let projected = steps(&result.stdout);
    assert_eq!(projected.len(), 1, "{}", result.stdout);
    assert!(projected[0].line.contains("-> approve"), "{}", result.stdout);
    let closing = closing(&result.stdout);
    assert!(closing.contains("stopped at gate: ws.1 [approve]"), "{closing}");
}

/// An agent whose state selects no edge on a clean exit is unsupported: the
/// projection names the state and does not pick an edge. §FS-rhei-schedule.2
#[test]
#[ignore = "red until #788: rhei schedule refuses to guess an agent's edge; implement removes this"]
fn schedule_stops_unsupported_where_no_edge_is_selected() {
    let machine = WORK_MACHINE.replace(
        "  - from: work\n    to: completed\n",
        "  - from: work\n    to: completed\n    condition: visitCount >= 99\n",
    );
    let fixture = ScheduleFixture::new(
        "schedule-unsupported",
        &machine,
        &["### Task 1: One\n**State:** work\n"],
    );
    let result = fixture.schedule(&[]);
    assert_eq!(
        result.status.code(),
        Some(1),
        "stdout:\n{}\nstderr:\n{}",
        result.stdout,
        result.stderr
    );
    let all = format!("{}{}", result.stdout, result.stderr);
    assert!(all.contains("unsupported: ws.1 [work]"), "{all}");
}

/// No agent, program or callback starts, and nothing under the fixture changes:
/// no plan edit, no `runtime/`, no run registry entry. §FS-rhei-schedule.5
#[test]
#[ignore = "red until #788: rhei schedule projects a program and callback without running them; implement removes this"]
fn schedule_starts_nothing_and_writes_nothing() {
    let machine = r#"name: schedule-readonly
version: 1
states:
  draft:
    initial: true
    description: Draft.
    agent: sentinel
  build:
    description: Build.
    program:
      command: {sentinel_program}
  completed:
    description: Done.
    final: true
  cancelled:
    description: Dropped.
    final: true
transitions:
  - from: draft
    to: build
    on_enter: {sentinel_cli}
  - from: build
    to: completed
    exit_code: 0
  - from: "*"
    to: cancelled
"#;
    let fixture = ScheduleFixture::new(
        "schedule-readonly",
        machine,
        &["### Task 1: Ship\n**State:** draft\n"],
    );
    let before = tree_with_dirs(&fixture.dir);
    let result = fixture.schedule(&[]);
    assert_eq!(
        result.status.code(),
        Some(0),
        "stdout:\n{}\nstderr:\n{}",
        result.stdout,
        result.stderr
    );
    let kinds: Vec<String> = steps(&result.stdout).into_iter().map(|step| step.kind).collect();
    assert_eq!(kinds, vec!["agent", "program"], "{}", result.stdout);
    assert!(!fixture.sentinel_ran(), "a worker or callback was started");
    assert_eq!(before, tree_with_dirs(&fixture.dir), "the projection wrote under its fixture");
}
