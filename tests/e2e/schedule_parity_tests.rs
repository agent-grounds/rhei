//! `rhei schedule` decides what `rhei run` decides, because it calls the same
//! functions: one test per shared part, each holding the projection to the
//! engine's own answer on the same plan. §FS-rhei-schedule.3

use std::fs;
use std::path::PathBuf;

use super::schedule_support::*;
use super::*;

const WORK_MACHINE: &str = r#"name: schedule-parity
version: 1
states:
  work:
    initial: true
    description: Work.
    agent: sentinel
{concurrent}  completed:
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

fn work_machine(concurrent: bool) -> String {
    WORK_MACHINE.replace("{concurrent}", if concurrent { "    concurrent: true\n" } else { "" })
}

const THREE_INDEPENDENT: &[&str] = &[
    "### Task 1: One\n**State:** work\n",
    "### Task 2: Two\n**State:** work\n",
    "### Task 3: Three\n**State:** work\n",
];

/// `examples/subtree-supervision`, copied to a private scratch directory.
fn subtree_supervision(prefix: &str) -> (TestDir, PathBuf) {
    let dir = unique_scratchpad_dir(prefix);
    let workspace = dir.join("subtree-supervision");
    copy_dir_recursive(&repo_root().join("examples/subtree-supervision"), &workspace);
    (dir, workspace)
}

/// The tickets a dry run's one pass would start, in its order.
fn would_spawn(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| line.strip_prefix("Would spawn: "))
        .filter_map(|rest| rest.split(" for Task ").nth(1))
        .filter_map(|rest| rest.split_whitespace().next())
        .map(str::to_string)
        .collect()
}

/// The ids the first admission line names after `admitted`.
fn first_admitted(stdout: &str) -> Vec<String> {
    let first = batches(stdout).into_iter().next().expect("an admission line");
    let admitted = first.split("admitted").nth(1).expect("the batch names what it admitted");
    admitted.split(',').map(|id| id.trim().to_string()).filter(|id| !id.is_empty()).collect()
}

/// The indented explanation lines after `heading`.
fn explanation(output: &str, heading: &str) -> Vec<String> {
    output
        .lines()
        .skip_while(|line| !line.ends_with(heading))
        .skip(1)
        .take_while(|line| line.starts_with("  "))
        .map(|line| line.trim().to_string())
        .collect()
}

/// The ready scan, the subtree barrier and edge selection: a real run of the
/// example starts exactly the tickets, states and visits the projection lists.
#[test]
fn schedule_matches_a_real_run_of_subtree_supervision() {
    let (_ran, ran) = subtree_supervision("schedule-parity-run");
    let real = run_cli("run", &ran, &ran.join("states.yaml"), &["--no-tui"]);
    assert_success(&real);
    let log = fs::read_to_string(ran.join("runtime/logs/subtree-supervision.log"))
        .expect("the mock logs every invocation");
    let started: Vec<String> = log
        .lines()
        .map(|line| line.replace("task=", "").replace("state=", "").replace("visit=", ""))
        .collect();

    let (_projected, projected) = subtree_supervision("schedule-parity-projection");
    let result = run_cli("schedule", &projected, &projected.join("states.yaml"), &[]);
    assert_eq!(result.status.code(), Some(0), "{}\n{}", result.stdout, result.stderr);
    let projection: Vec<String> = steps(&result.stdout)
        .into_iter()
        .map(|step| {
            let visit = step.line.split(" visit ").nth(1).and_then(|rest| rest.split(' ').next());
            format!("{} {} {}", step.task, step.state, visit.expect("a visit"))
        })
        .collect();
    assert_eq!(projection, started, "projection:\n{}\nreal run:\n{log}", result.stdout);
}

/// `--parallel` admission: the first admission is the dry run's first pass.
#[test]
fn schedule_admits_what_the_dry_run_would_spawn_under_parallel() {
    let fixture =
        ScheduleFixture::new("schedule-parity-admit", &work_machine(true), THREE_INDEPENDENT);
    let dry = run_cli(
        "run",
        &fixture.workspace,
        &fixture.machine,
        &["--dry-run", "--no-tui", "--parallel", "2"],
    );
    assert_success(&dry);
    let spawned = would_spawn(&dry.stdout);
    assert_eq!(spawned.len(), 2, "{}", dry.stdout);

    let result = fixture.schedule(&["--parallel", "2"]);
    assert_eq!(result.status.code(), Some(0), "{}\n{}", result.stdout, result.stderr);
    assert_eq!(first_admitted(&result.stdout), spawned, "{}", result.stdout);
}

/// Non-concurrent claims: a state without `concurrent: true` admits one ticket
/// whatever `--parallel` allows, and defers the rest, in both commands.
#[test]
fn schedule_defers_non_concurrent_tickets_like_the_dry_run() {
    let fixture =
        ScheduleFixture::new("schedule-parity-claims", &work_machine(false), THREE_INDEPENDENT);
    let dry = run_cli(
        "run",
        &fixture.workspace,
        &fixture.machine,
        &["--dry-run", "--no-tui", "--parallel", "4"],
    );
    assert_success(&dry);
    let dry_output = format!("{}{}", dry.stdout, dry.stderr);
    assert!(dry_output.contains("non-concurrent"), "{dry_output}");
    let spawned = would_spawn(&dry.stdout);

    let result = fixture.schedule(&["--parallel", "4"]);
    assert_eq!(result.status.code(), Some(0), "{}\n{}", result.stdout, result.stderr);
    assert_eq!(first_admitted(&result.stdout), spawned, "{}", result.stdout);
    assert_eq!(batches(&result.stdout).len(), 3, "one claim at a time:\n{}", result.stdout);
    assert!(!result.stdout.contains("alongside"), "{}", result.stdout);
}

/// The halted-task report: a stall is explained in the dry run's own words.
#[test]
fn schedule_explains_a_stall_like_the_dry_run() {
    let fixture = ScheduleFixture::new(
        "schedule-parity-stall",
        &work_machine(true),
        &[
            "### Task 1: Dropped\n**State:** cancelled\n",
            "### Task 2: Waits\n**State:** work\n**Prior:** Task 1\n",
        ],
    );
    let dry = run_cli("run", &fixture.workspace, &fixture.machine, &["--dry-run", "--no-tui"]);
    let dry_output = format!("{}{}", dry.stdout, dry.stderr);
    let expected = explanation(&dry_output, "Why each remaining ticket is not moving:");
    assert!(!expected.is_empty(), "the dry run explains the stall:\n{dry_output}");

    let result = fixture.schedule(&[]);
    assert_eq!(result.status.code(), Some(1), "{}\n{}", result.stdout, result.stderr);
    assert!(closing(&result.stdout).contains("stalled"), "{}", result.stdout);
    assert_eq!(
        explanation(&result.stdout, "Why each remaining ticket is not moving:"),
        expected,
        "{}",
        result.stdout
    );
    assert!(!fixture.sentinel_ran());
}
