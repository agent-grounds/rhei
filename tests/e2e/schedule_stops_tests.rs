//! Where `rhei schedule` stops short of a plan's end, and what it narrows to
//! (§FS-rhei-schedule.1 §FS-rhei-schedule.4): the `--rhei` scope, the
//! decision limit, a poll the policy cannot settle, and a plan with no agent.

use std::fs;

use super::schedule_support::*;
use super::*;

const LOOP_MACHINE: &str = r#"name: schedule-loop
version: 1
states:
  work:
    initial: true
    description: Loops.
    agent: sentinel
  completed:
    description: Done.
    final: true
  cancelled:
    description: Dropped.
    final: true
transitions:
  - from: work
    to: work
  - from: work
    to: completed
    condition: visitCount >= 99999
  - from: "*"
    to: cancelled
"#;

/// `--rhei` narrows the projection to the named rhei, and an id the project
/// does not have is refused, exit 1. §FS-rhei-schedule.1
#[test]
fn schedule_narrows_to_the_named_rhei() {
    let dir = unique_temp_dir("schedule-rhei-scope");
    let agent = write_python_agent(&dir, "agent.py", "pass\n");
    let project = dir.join("proj");
    let files = [
        ("index.panta.md", "# Panta: Two rheis\n"),
        ("one/index.rhei.md", "# Rhei: One\n"),
        ("one/tasks/01-task.md", "### Task 1: First\n**State:** work\n"),
        ("two/index.rhei.md", "# Rhei: Two\n"),
        ("two/tasks/01-task.md", "### Task 1: Second\n**State:** work\n"),
    ];
    for (path, text) in files {
        let path = project.join(path);
        fs::create_dir_all(path.parent().expect("a plan file has a parent")).expect("plan dir");
        fs::write(&path, text).expect("write plan file");
    }
    let settings = project.join(".agent-grounds/rhei");
    fs::create_dir_all(&settings).expect("create settings directory");
    let body = format!(
        r#"{{"defaults": {{"agent": "sentinel"}},
  "agents": {{"sentinel": {{"command": {}, "prompt_flag": "--prompt", "family": "claude-code", "timeout": "5m"}}}}}}"#,
        fixture_command(&agent)
    );
    fs::write(settings.join("settings.json"), body).expect("write settings");
    let machine = write_fixture_file(&dir, "states.yaml", &LOOP_MACHINE.replace(
        "  - from: work\n    to: work\n  - from: work\n    to: completed\n    condition: visitCount >= 99999\n",
        "  - from: work\n    to: completed\n",
    ));

    let narrowed = run_cli("schedule", &project, &machine, &["--rhei", "two"]);
    assert_eq!(narrowed.status.code(), Some(0), "{}\n{}", narrowed.stdout, narrowed.stderr);
    let tasks: Vec<String> = steps(&narrowed.stdout).into_iter().map(|step| step.task).collect();
    assert_eq!(tasks, ["two.1"], "{}", narrowed.stdout);

    let unknown = run_cli("schedule", &project, &machine, &["--rhei", "nosuch"]);
    assert_eq!(unknown.status.code(), Some(1), "{}\n{}", unknown.stdout, unknown.stderr);
    assert!(unknown.stderr.contains("unknown rhei"), "{}", unknown.stderr);
}

/// A plan that never ends is projected to the 10,000-decision limit, where
/// the projection stops on a whole step, exit 1. §FS-rhei-schedule.4
#[test]
fn schedule_stops_at_the_decision_limit() {
    let fixture = ScheduleFixture::new(
        "schedule-limit",
        LOOP_MACHINE,
        &["### Task 1: Spin\n**State:** work\n"],
    );
    let result = fixture.schedule(&[]);
    assert_eq!(result.status.code(), Some(1), "{}", result.stderr);
    assert_eq!(steps(&result.stdout).len(), 5_000, "each step is a start and an ending");
    let closing = closing(&result.stdout);
    assert!(closing.contains("stopped after the 10000-decision limit"), "{closing}");
    let last = result.stdout.lines().rev().nth(1).expect("a line before the closing one");
    assert!(!last.starts_with("batch "), "no admission without its step: {last}");
    assert!(!fixture.sentinel_ran());
}

/// A poll whose exit-0 edge is its own retry is not guessed past: the
/// projection stops unsupported and names the state. §FS-rhei-schedule.2
#[test]
fn schedule_stops_unsupported_on_a_polls_retry() {
    let machine = r#"name: schedule-poll
version: 1
states:
  watch:
    initial: true
    description: Poll until something changes.
    program:
      command: {sentinel_program}
    poll:
      interval: 1m
      max_attempts: 3
  completed:
    description: Done.
    final: true
  cancelled:
    description: Dropped.
    final: true
transitions:
  - from: watch
    to: watch
    exit_code: 0
  - from: watch
    to: completed
    exit_code: 1
  - from: watch
    to: cancelled
    condition: pollAttempts >= pollMaxAttempts
  - from: "*"
    to: cancelled
"#;
    let fixture =
        ScheduleFixture::new("schedule-poll", machine, &["### Task 1: Watch\n**State:** watch\n"]);
    let result = fixture.schedule(&[]);
    assert_eq!(result.status.code(), Some(1), "{}\n{}", result.stdout, result.stderr);
    let all = format!("{}{}", result.stdout, result.stderr);
    assert!(all.contains("unsupported: ws.1 [watch]"), "{all}");
    assert!(all.contains("retry"), "{all}");
    assert!(!fixture.sentinel_ran());
}

/// A plan whose state resolves no agent is refused in `rhei schedule`'s words:
/// the settings and the state's `agent:`, and no `--agent` it does not take.
/// §FS-rhei-schedule.4 §FS-rhei-agents.1.4
#[test]
fn schedule_names_its_own_remedies_when_no_agent_is_configured() {
    let machine = r#"name: schedule-no-agent
version: 1
states:
  work:
    initial: true
    description: Work with no agent named.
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
    let fixture = ScheduleFixture::new(
        "schedule-no-agent",
        machine,
        &["### Task 1: Work\n**State:** work\n"],
    );
    fs::write(fixture.workspace.join(".agent-grounds/rhei/settings.json"), "{}\n")
        .expect("drop the default agent");
    let result = fixture.schedule(&[]);
    assert_eq!(result.status.code(), Some(1), "{}\n{}", result.stdout, result.stderr);
    let stderr = &result.stderr;
    for remedy in ["no agent configured", "defaults.agent", "the state's `agent:`", "rhei schedule"]
    {
        assert!(stderr.contains(remedy), "names {remedy}:\n{stderr}");
    }
    assert!(!stderr.contains("--agent"), "schedule takes no --agent:\n{stderr}");
    assert!(!stderr.contains("rhei run"), "no run was made:\n{stderr}");
    assert!(!stderr.contains("<plan>"), "the remedy names the projected target:\n{stderr}");
}
