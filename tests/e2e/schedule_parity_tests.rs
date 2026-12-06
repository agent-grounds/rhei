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

/// A plan whose every agent and program logs `<task> <state> <visit>` to
/// `started.log` beside it and leaves its result, so a real run of it says
/// what it started; its ledger says every move it made, callbacks included.
struct LoggedPlan {
    dir: TestDir,
    plan: PathBuf,
    machine: PathBuf,
}

impl LoggedPlan {
    /// `files` are the plan's own, under `ws/`; `machine` and `settings` may
    /// say `{logger}` where the logger's command goes.
    fn new(prefix: &str, machine: &str, settings: &str, files: &[(&str, &str)]) -> Self {
        let dir = unique_temp_dir(prefix);
        let logger = write_python_agent(
            &dir,
            "logger.py",
            // Only a ticket's invocation names a task; a run's own probe of the agent does not.
            "task = env('RHEI_TASK_ID')\nif task:\n    append(pathlib.Path(__file__).parent / 'started.log', '%s %s %s\\n' % (\n        task, env('RHEI_STATE', '?'), env('RHEI_VISIT_COUNT', '1')))\n    result('## Result\\n\\ndone\\n')\n",
        );
        let command = fixture_command(&logger);
        let plan = dir.join("ws");
        for (path, text) in files {
            let path = plan.join(path);
            fs::create_dir_all(path.parent().expect("a plan file has a parent")).expect("plan dir");
            fs::write(&path, text).expect("write plan file");
        }
        let settings_dir = plan.join(".agent-grounds/rhei");
        fs::create_dir_all(&settings_dir).expect("create settings directory");
        fs::write(settings_dir.join("settings.json"), settings.replace("{logger}", &command))
            .expect("write settings");
        let machine =
            write_fixture_file(&dir, "states.yaml", &machine.replace("{logger}", &command));
        assert_success(&run_cli("validate", &plan, &machine, &[]));
        Self { dir, plan, machine }
    }

    /// The real run's invocations as `<task> <state> <visit>`, and its ledger
    /// at `ledger` (relative to the plan) as `<task> <from>@<to>`.
    fn run(&self, ledger: &str) -> (Vec<String>, Vec<String>) {
        assert_success(&run_cli(
            "run",
            &self.plan,
            &self.machine,
            &["--no-tui", "--parallel", "1"],
        ));
        let read = |path: PathBuf| {
            fs::read_to_string(&path)
                .unwrap_or_else(|err| panic!("{} should exist: {err}", path.display()))
                .lines()
                .map(str::to_string)
                .collect::<Vec<_>>()
        };
        (read(self.dir.join("started.log")), read(self.plan.join(ledger)))
    }
}

/// The projection's agent and program steps as `<task> <state> <visit>`, and
/// every step's move as `<task> <state>@<outcome>`.
fn projected(stdout: &str) -> (Vec<String>, Vec<String>) {
    let (mut started, mut moves) = (Vec::new(), Vec::new());
    for step in steps(stdout) {
        let after = |marker: &str| {
            step.line.split(marker).nth(1).and_then(|rest| rest.split([' ', ';']).next())
        };
        if step.kind != "callback" {
            started.push(format!(
                "{} {} {}",
                step.task,
                step.state,
                after(" visit ").expect("a visit")
            ));
        }
        moves.push(format!("{} {}@{}", step.task, step.state, after(" -> ").expect("an outcome")));
    }
    (started, moves)
}

const LOGGER_DEFAULT: &str = r#"{"defaults": {"agent": "logger"},
  "agents": {"logger": {"command": {logger}, "prompt_flag": "--prompt", "family": "claude-code", "timeout": "5m"}}}"#;

/// The pass plan, at `--parallel 1`: a pass runs its programs one after
/// another and then its one agent, and only the next pass sees what they
/// unblocked, so a program whose prior the first one finished waits for it.
/// The projection orders tasks, states and visits as a real run does.
/// §FS-rhei-schedule.3 §FS-rhei-run.3
#[test]
fn schedule_orders_programs_and_agents_like_a_real_run() {
    let machine = r#"name: schedule-parity-mix
version: 1
states:
  build:
    initial: true
    description: A program.
    concurrent: true
    program:
      command: {logger}
  work:
    description: An agent.
    concurrent: true
    agent: logger
  completed:
    description: Done.
    final: true
  cancelled:
    description: Dropped.
    final: true
transitions:
  - from: build
    to: completed
    exit_code: 0
  - from: work
    to: completed
  - from: "*"
    to: cancelled
"#;
    let plan = LoggedPlan::new(
        "schedule-parity-mix",
        machine,
        LOGGER_DEFAULT,
        &[
            ("index.rhei.md", "# Rhei: Mix\n"),
            ("tasks/01-task.md", "### Task 1: Build one\n**State:** build\n"),
            ("tasks/02-task.md", "### Task 2: Build two\n**State:** build\n"),
            ("tasks/03-task.md", "### Task 3: Work\n**State:** work\n"),
            (
                "tasks/04-task.md",
                "### Task 4: Build after one\n**State:** build\n**Prior:** Task 1\n",
            ),
        ],
    );
    let result = run_cli("schedule", &plan.plan, &plan.machine, &["--parallel", "1"]);
    assert_eq!(result.status.code(), Some(0), "{}\n{}", result.stdout, result.stderr);
    let (started, moves) = plan.run("runtime/state-transitions.log");
    assert_eq!(started, ["ws.1 build 1", "ws.2 build 1", "ws.3 work 1", "ws.4 build 1"]);
    assert_eq!(projected(&result.stdout), (started, moves), "{}", result.stdout);
}

/// Callback-only advances: every candidate advances once at its pass's start,
/// before the agent the pass admits, and never in the middle of a pass. A
/// project with no default agent advances its agentless states this way.
/// §FS-rhei-schedule.3 §FS-rhei-run.3
#[test]
fn schedule_advances_callbacks_like_a_real_run() {
    let machine = r#"name: schedule-parity-callbacks
version: 1
states:
  a:
    initial: true
    description: No agent.
  b:
    description: No agent either.
  work:
    description: An agent.
    agent: logger
  completed:
    description: Done.
    final: true
  cancelled:
    description: Dropped.
    final: true
transitions:
  - from: a
    to: b
  - from: b
    to: completed
  - from: work
    to: completed
  - from: "*"
    to: cancelled
"#;
    let settings = r#"{"agents": {"logger": {"command": {logger}, "prompt_flag": "--prompt", "family": "claude-code", "timeout": "5m"}}}"#;
    let plan = LoggedPlan::new(
        "schedule-parity-callbacks",
        machine,
        settings,
        &[
            ("index.panta.md", "# Panta: Callbacks\n"),
            ("cb/index.rhei.md", "# Rhei: Callbacks\n"),
            ("cb/tasks/01-task.md", "### Task 1: Agentless\n**State:** a\n"),
            ("cb/tasks/02-task.md", "### Task 2: Agent\n**State:** work\n"),
        ],
    );
    let result = run_cli("schedule", &plan.plan, &plan.machine, &[]);
    assert_eq!(result.status.code(), Some(0), "{}\n{}", result.stdout, result.stderr);
    let kinds: Vec<String> = steps(&result.stdout).into_iter().map(|step| step.kind).collect();
    assert_eq!(kinds, ["callback", "agent", "callback"], "{}", result.stdout);
    let (started, moves) = plan.run("cb/runtime/state-transitions.log");
    assert_eq!(moves, ["cb.1 a@b", "cb.2 work@completed", "cb.1 b@completed"]);
    assert_eq!(projected(&result.stdout), (started, moves), "{}", result.stdout);
}
