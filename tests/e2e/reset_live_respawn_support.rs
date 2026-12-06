//! The world of agent-grounds/rhei#837: a supervisor that, during its own
//! visit, runs `rhei reset --task` on a child the live run already finished,
//! so the run has to spawn that child again under the run id it already used.
//!
//! The supervisor snapshots every evidence start record before each reset, so
//! a case can tell that the reset kept the first spawn's record byte for byte,
//! and takes a summary checkpoint, which a case replays after the run.
//!
//! A second world reopens a ticket the run halted on a spent visit rather than
//! one it finished, for the `spent_visit_halt` record its next spending writes.

// §FS-rhei-reset.2.5.3 §FS-rhei-evidence.2.1 §FS-rhei-evidence.10.1 §FS-rhei-run-json.2.1
use std::fs;
use std::path::PathBuf;

use super::budget_support::{agent_defaults, home_for, write_machine_settings};
use super::supervision_tests::{
    setup_supervision, setup_supervision_with_agent, supervision_agent_script, supervision_machine,
    REVIEW_FIX_PLAN,
};
use super::*;

/// Spliced into the supervisor's arm: on each visit `resets` names, take a
/// summary checkpoint and keep a copy of every start record, then reopen
/// `plan.1.1` from the workspace root and log what reset said.
const RESET_HOOK: &str = r#"    if visit in RESETS:
        import shutil
        import subprocess
        checkpoint = subprocess.run(
            [RHEI, '--state-machine', str(root / 'states.yaml'), 'summary',
             str(root / 'plan.rhei.md'), '--print-checkpoint'],
            capture_output=True, text=True)
        write(root / 'witness' / ('checkpoint-' + visit + '.json'), checkpoint.stdout)
        held = root / 'witness' / ('before-reset-' + visit)
        held.mkdir(parents=True, exist_ok=True)
        for start in sorted((root / 'runtime' / 'evidence' / 'runs').glob('*/*.start.json')):
            shutil.copyfile(str(start), str(held / (start.parent.name + '--' + start.name)))
        # From the root, as docs/cli-examples.md runs it: `RHEI_ROOT` spells the
        # temporary root uncanonicalized on macOS and Windows.
        reset = subprocess.run(
            [RHEI, '--state-machine', 'states.yaml', 'reset', 'plan.rhei.md',
             '--task', 'plan.1.1', '--yes'],
            cwd=str(root), capture_output=True, text=True)
        write(root / 'witness' / ('reset-' + visit + '.log'),
              'exit={}\n{}{}'.format(reset.returncode, reset.stdout, reset.stderr))
"#;

/// A `review` that is a program rather than an agent, for the case that pins
/// one identity rule across both kinds of spawn. §FS-rhei-evidence.2.1
const REVIEW_PROGRAM: &str = r#"root = pathlib.Path(env('RHEI_ROOT'))
task = env('RHEI_TASK_ID')
append(root / 'runtime' / 'logs' / 'spawns.log', '{} review program\n'.format(task))
write(root / 'runtime' / 'review' / (task + '.md'), 'Findings from {}.\n'.format(task))
result('## Result\n\nTask {} reviewed by a program.\n'.format(task))
"#;

/// One scenario: its directory, plan and machine.
pub(super) struct LiveReset {
    pub(super) _dir: TestDir,
    pub(super) root: PathBuf,
    pub(super) plan: PathBuf,
    pub(super) machine: PathBuf,
}

/// Python literal for a string: JSON's spelling is one Python accepts.
fn py(text: &str) -> String {
    serde_json::to_string(text).expect("a string serializes")
}

fn hook(visits: &[u32]) -> String {
    let visits: Vec<String> = visits.iter().map(|visit| py(&visit.to_string())).collect();
    RESET_HOOK
        .replace("RESETS", &format!("({},)", visits.join(", ")))
        .replace("RHEI", &py(&rhei_binary().display().to_string()))
}

/// The §FS-rhei-supervision.7 chain whose supervisor reopens its finished
/// `plan.1.1` on each of `visits`. Visit 2 follows the child's first finish,
/// visit 3 its second.
pub(super) fn agent_world(prefix: &str, visits: &[u32]) -> LiveReset {
    let (dir, plan, machine) = setup_supervision(
        prefix,
        REVIEW_FIX_PLAN,
        &supervision_machine("child-terminal", "completed"),
        &hook(visits),
    );
    let root = dir.to_path_buf();
    LiveReset { _dir: dir, root, plan, machine }
}

/// The same chain with `review` run by a program.
pub(super) fn program_world(prefix: &str, visits: &[u32]) -> LiveReset {
    let agent = supervision_agent_script(&hook(visits));
    let (dir, plan, machine) = setup_supervision_with_agent(
        prefix,
        REVIEW_FIX_PLAN,
        &supervision_machine("child-terminal", "completed"),
        &agent,
    );
    let script = write_python_agent(&dir, "review-program.py", REVIEW_PROGRAM);
    let text = fs::read_to_string(&machine).expect("read the machine");
    let review = "    description: Review\n    agent: mock\n";
    assert!(text.contains(review), "fixture: the machine has an agent review:\n{text}");
    let program = format!(
        "    description: Review\n    program:\n      command: {}\n    program_timeout: 30s\n",
        fixture_command(&script)
    );
    fs::write(&machine, text.replace(review, &program)).expect("write the machine");
    let root = dir.to_path_buf();
    LiveReset { _dir: dir, root, plan, machine }
}

impl LiveReset {
    pub(super) fn run(&self) -> CliRun {
        run_cli("run", &self.plan, &self.machine, &["--no-tui", "--no-callbacks"])
    }

    /// What the supervisor's `rhei reset` on `visit` printed, `exit=<code>` first.
    pub(super) fn reset_log(&self, visit: u32) -> String {
        let path = self.root.join(format!("witness/reset-{visit}.log"));
        fs::read_to_string(&path)
            .unwrap_or_else(|err| panic!("the supervisor's visit {visit} never reset: {err}"))
    }

    /// Every start record under the evidence store, as `(path, record)`.
    pub(super) fn start_records(&self) -> Vec<(PathBuf, serde_json::Value)> {
        let mut found = Vec::new();
        let runs = self.root.join("runtime/evidence/runs");
        for run in fs::read_dir(&runs).into_iter().flatten().flatten() {
            for entry in fs::read_dir(run.path()).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.to_string_lossy().ends_with(".start.json") {
                    let text = fs::read_to_string(&path).expect("read a start record");
                    found.push((path, serde_json::from_str(&text).expect("a start record parses")));
                }
            }
        }
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found
    }

    /// The `invocation_id` of every start record of `plan.1.1` in `review`.
    pub(super) fn review_identities(&self) -> Vec<String> {
        self.start_records()
            .into_iter()
            .filter(|(_, record)| record["task_id"] == "plan.1.1" && record["state"] == "review")
            .filter_map(|(_, record)| record["invocation_id"].as_str().map(str::to_string))
            .collect()
    }

    /// Every start record the supervisor copied before its `visit` reset, as
    /// `(the store path it was copied from, the bytes it had then)`.
    pub(super) fn snapshot_before(&self, visit: u32) -> Vec<(PathBuf, Vec<u8>)> {
        let held = self.root.join(format!("witness/before-reset-{visit}"));
        let mut found: Vec<(PathBuf, Vec<u8>)> = fs::read_dir(&held)
            .unwrap_or_else(|err| panic!("no snapshot before reset {visit}: {err}"))
            .flatten()
            .map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let (run, file) = name.split_once("--").expect("<run>--<file>");
                let origin = self.root.join("runtime/evidence/runs").join(run).join(file);
                (origin, fs::read(entry.path()).expect("read the copy"))
            })
            .collect();
        found.sort();
        found
    }

    /// Every agent the run spawned, by the spawn log: a program's line ends
    /// in `program`, and a program is never charged. §FS-rhei-budgets.4.2
    pub(super) fn agent_spawns(&self) -> u64 {
        let log = fs::read_to_string(self.root.join("runtime/logs/spawns.log")).unwrap_or_default();
        log.lines().filter(|line| !line.ends_with(" program")).count() as u64
    }

    /// `rhei budget show <plan> --format json`, parsed.
    pub(super) fn budget(&self) -> serde_json::Value {
        let plan = self.plan.display().to_string();
        let shown = rhei_command(isolated_home_for(&self.plan))
            .args(["budget", "show", &plan, "--format", "json"])
            .output()
            .expect("rhei budget show runs");
        serde_json::from_slice(&shown.stdout)
            .unwrap_or_else(|err| panic!("budget show --format json: {err}\n{}", stderr(&shown)))
    }

    /// Lines of the spawn log for `plan.1.1` in `review`, from either kind.
    pub(super) fn review_spawns(&self) -> usize {
        fs::read_to_string(self.root.join("runtime/logs/spawns.log"))
            .unwrap_or_default()
            .lines()
            .filter(|line| line.starts_with("plan.1.1 review"))
            .count()
    }
}

/// The run's whole output, for a failure message.
pub(super) fn said(run: &CliRun) -> String {
    format!("exit {:?}\n--- stdout\n{}\n--- stderr\n{}", run.status.code(), run.stdout, run.stderr)
}

/// The collision this ticket reports, so a red case says which way it is red.
pub(super) fn assert_no_collision(run: &CliRun) {
    let all = format!("{}{}", run.stdout, run.stderr);
    assert!(
        !(all.contains("evidence start record") && all.contains("File exists")),
        "the re-spawn collided with the first spawn's evidence start record:\n{}",
        said(run)
    );
}

/// `plan.1` has one attempt and never writes its declared output, so each of
/// its visits is spent. Separate ticket files and a concurrent state keep
/// `--parallel 2` in the worker pool (§FS-rhei-run.2.5).
const SPENT_MACHINE: &str = r#"name: spent-visit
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

/// Each ticket logs its spawn and writes its result. `plan.2`, independent of
/// `plan.1`, waits until the run has written `plan.1`'s first
/// `spent_visit_halt` to `runtime/events.jsonl`. Then it reopens `plan.1` from
/// the workspace root, logs what the reset said and delivers its own output.
const SPENT_AGENT: &str = r#"import subprocess
import time
# Relative where the root is also the working directory. §FS-rhei-agents.4.1
root = pathlib.Path(os.path.abspath(env('RHEI_ROOT')))
task = env('RHEI_TASK_ID')
append(root / 'runtime' / 'spawns.log', task + '\n')
write(root / 'runtime' / 'results' / (task + '.md'), 'tried\n')
if task == 'plan.2':
    events = root / 'runtime' / 'events.jsonl'
    until = time.monotonic() + 60
    halted = False
    while not halted and time.monotonic() < until:
        text = events.read_text(encoding='utf-8') if events.exists() else ''
        halted = any('"spent_visit_halt"' in line and '"plan.1"' in line
                     for line in text.splitlines())
        if not halted:
            time.sleep(0.05)
    reset = subprocess.run(
        [RHEI_BINARY, '--state-machine', 'states.yaml', 'reset', '.', '--task', 'plan.1', '--yes'],
        cwd=str(root), capture_output=True, text=True)
    write(root.parent / 'reset.log', 'exit={}\nwaited for the halt: {}\n{}{}'.format(
        reset.returncode, halted, reset.stdout, reset.stderr))
    write(root / 'runtime' / 'exports' / task / 'delivery.md', 'done\n')
"#;

/// The world of author note 5 on #789: a spent visit reopened in its live run.
pub(super) struct SpentReset {
    temp: TestDir,
    dir: PathBuf,
}

impl SpentReset {
    pub(super) fn new() -> Self {
        let temp = unique_temp_dir("rhei-837-spent-reset");
        let dir = temp.join("plan");
        fs::create_dir_all(dir.join("tasks")).expect("create the plan");
        write_fixture_file(&dir, "index.rhei.md", "# Rhei: Spent visit reopened\n");
        write_fixture_file(&dir, "tasks/1.md", "### Task 1: Deliver\n**State:** work\n");
        write_fixture_file(&dir, "tasks/2.md", "### Task 2: Reopen\n**State:** work\n");
        write_fixture_file(&dir, "states.yaml", SPENT_MACHINE);
        let body = SPENT_AGENT.replace("RHEI_BINARY", &py(&rhei_binary().display().to_string()));
        let agent = write_python_agent(&temp, "agent.py", &body);
        write_machine_settings(&dir, &agent_defaults(&agent, ""));
        Self { temp, dir }
    }

    /// `rhei run . --json`, alone or with `--parallel 2`.
    pub(super) fn run(&self, parallel: bool) -> CliRun {
        let mut args = vec!["run", ".", "--json", "--no-callbacks", "--no-dashboard"];
        if parallel {
            args.extend(["--parallel", "2"]);
        }
        let mut command = rhei_command(home_for(&self.dir));
        let out = command
            .current_dir(&self.dir)
            .env("GIT_CEILING_DIRECTORIES", &self.dir)
            .args(["--state-machine", "states.yaml"])
            .args(args)
            .output()
            .expect("rhei run starts");
        CliRun::from(&out)
    }

    /// What `plan.2`'s reset printed, `exit=<code>` first; `run` says why not.
    pub(super) fn reset_log(&self, run: &CliRun) -> String {
        fs::read_to_string(self.temp.join("reset.log"))
            .unwrap_or_else(|err| panic!("plan.2 never reset plan.1: {err}\n{}", said(run)))
    }

    /// How often `ticket` was spawned.
    pub(super) fn spawns_of(&self, ticket: &str) -> usize {
        let log = fs::read_to_string(self.dir.join("runtime/spawns.log")).unwrap_or_default();
        log.lines().filter(|line| *line == ticket).count()
    }
}
