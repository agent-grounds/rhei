//! What the outcome policy leaves behind (§FS-rhei-schedule.2): the declared
//! outputs, exports and results a settled step is assumed to leave are read by
//! the run's own readiness and completion checks, a re-entered state's new
//! visit is not taken for done, and a supervisor's brief, which the projection
//! never writes, stalls with that said.

use std::fs;
use std::path::PathBuf;

use super::schedule_support::*;
use super::*;

/// A producer's declared output and its `**Provides:**` export are what its
/// consumer's required inputs name; the projection leaves both, so the
/// consumer runs instead of stalling on files a real run would have written.
/// §FS-rhei-schedule.2
#[test]
fn schedule_hands_a_producers_outputs_and_exports_to_its_consumer() {
    let machine = r#"name: schedule-handoff
version: 1
states:
  produce:
    initial: true
    description: Produce.
    agent: sentinel
    outputs:
      - name: draft
        path: runtime/out/{task_id}.md
        description: The draft.
  consume:
    description: Consume.
    agent: sentinel
    inputs:
      - name: draft
        path: runtime/out/ws.1.md
        description: The producer's draft.
      - name: data
        path: runtime/exports/ws.1/data.md
        description: The producer's export.
  completed:
    description: Done.
    final: true
  cancelled:
    description: Dropped.
    final: true
transitions:
  - from: produce
    to: completed
  - from: consume
    to: completed
  - from: "*"
    to: cancelled
"#;
    let fixture = ScheduleFixture::new(
        "schedule-handoff",
        machine,
        &[
            "### Task 1: Produce\n**State:** produce\n**Provides:** data\n",
            "### Task 2: Consume\n**State:** consume\n**Prior:** Task 1\n**Consumes:** 1:data\n",
        ],
    );
    let result = fixture.schedule(&[]);
    assert_eq!(result.status.code(), Some(0), "{}\n{}", result.stdout, result.stderr);
    let order: Vec<(String, String)> =
        steps(&result.stdout).into_iter().map(|step| (step.task, step.state)).collect();
    let expected =
        [("ws.1", "produce"), ("ws.2", "consume")].map(|(id, state)| (id.into(), state.into()));
    assert_eq!(order, expected, "{}", result.stdout);
    assert!(closing(&result.stdout).contains("complete; no gate reached"), "{}", result.stdout);
    assert!(!fixture.workspace.join("runtime/out").exists(), "the projection wrote an output");
    assert!(!fixture.sentinel_ran());
}

/// `examples/review-fix-visits` keys its artifacts by visit: the fix reads the
/// review of its own visit, and the review's second visit is new work, not the
/// first visit's output read as done. The projection walks both rounds.
/// §FS-rhei-schedule.2
#[test]
fn schedule_walks_every_visit_of_review_fix_visits() {
    let dir = unique_scratchpad_dir("schedule-review-fix-visits");
    let workspace = dir.join("review-fix-visits");
    copy_dir_recursive(&repo_root().join("examples/review-fix-visits"), &workspace);
    let agent = write_python_agent(&dir, "agent.py", "pass\n");
    let settings = workspace.join(".agent-grounds/rhei");
    fs::create_dir_all(&settings).expect("create settings directory");
    let body = format!(
        r#"{{"defaults": {{"agent": "quiet"}},
  "agents": {{"quiet": {{"command": {}, "prompt_flag": "--prompt", "family": "claude-code", "timeout": "5m"}}}}}}"#,
        fixture_command(&agent)
    );
    fs::write(settings.join("settings.json"), body).expect("write settings");

    let result = run_cli("schedule", &workspace, &workspace.join("states.yaml"), &[]);
    assert_eq!(result.status.code(), Some(0), "{}\n{}", result.stdout, result.stderr);
    let order: Vec<String> = steps(&result.stdout)
        .into_iter()
        .map(|step| {
            let visit = step.line.split(" visit ").nth(1).and_then(|rest| rest.split(' ').next());
            format!("{} {}", step.state, visit.expect("a visit"))
        })
        .collect();
    assert_eq!(order, ["review 1", "fix 1", "review 2", "fix 2"], "{}", result.stdout);
    assert!(closing(&result.stdout).contains("complete; no gate reached"), "{}", result.stdout);
    assert!(!workspace.join("runtime/reviews").exists(), "the projection wrote a review");
}

/// A child whose state requires its supervisor's brief stalls: the projection
/// writes no brief, and the explanation says so beside the run report's words.
/// §FS-rhei-schedule.2 §FS-rhei-schedule.4.1
#[test]
fn schedule_says_a_supervisors_brief_is_not_modelled() {
    let machine = r#"name: schedule-brief
version: 1
states:
  supervising:
    initial: true
    execute_on: descendant-terminal
    description: Supervises its subtree.
    agent: sentinel
    visits: 4
  review:
    description: Review as briefed.
    agent: sentinel
    inputs:
      - name: brief
        path: runtime/supervise/{task_id}.md
        description: The supervisor's brief.
  completed:
    description: Done.
    final: true
  cancelled:
    description: Dropped.
    final: true
transitions:
  - from: supervising
    to: completed
    condition: openDescendants < 1
  - from: supervising
    to: supervising
  - from: review
    to: completed
  - from: "*"
    to: cancelled
"#;
    let fixture = ScheduleFixture::new(
        "schedule-brief",
        machine,
        &["### Task 1: Lead\n**State:** supervising\n\n#### Task 1.1: Review\n**State:** review\n"],
    );
    let result = fixture.schedule(&[]);
    assert_eq!(result.status.code(), Some(1), "{}\n{}", result.stdout, result.stderr);
    assert!(closing(&result.stdout).contains("stalled"), "{}", result.stdout);
    let missing = PathBuf::from("runtime").join("supervise").join("ws.1.1.md");
    let lines: Vec<&str> =
        result.stdout.lines().filter(|line| line.contains("Task ws.1.1 (review)")).collect();
    assert!(
        lines.iter().any(|line| line.contains("required input(s) not found")
            && line.contains(&missing.display().to_string())),
        "the run report's words stay:\n{}",
        result.stdout
    );
    assert!(
        lines
            .iter()
            .any(|line| line.contains("the supervisor's brief is not modelled by the projection")),
        "the stall says the brief is not modelled:\n{}",
        result.stdout
    );
    assert!(!fixture.sentinel_ran());
}
