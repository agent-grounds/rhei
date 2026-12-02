//! An agent whose log's storage refuses writes for a while and then has room
//! again, as `/home` did in agent-grounds/rhei#780. The fake agent is portable;
//! only the Linux tests preload `fixtures/agent-log-failures.c`, which is what
//! makes the storage refuse. §FS-rhei-agent-log-failure §REQ-cross-platform.4

use super::evidence_support::{end_for, records};
use super::*;

/// The gap marker's one line, exactly as §FS-rhei-agent-log-failure.4 writes it.
pub(super) const GAP: &str =
    "[rhei: log gap: output was lost here while the log could not be written]";

/// The incomplete-log note's one line, exactly as §FS-rhei-agent-log-failure.5
/// writes it.
pub(super) const NOTE: &str =
    "agent log incomplete: output was lost while the log could not be written";

/// What the fake agent does, written beside it as `scenario.json`.
#[derive(Clone, Copy)]
pub(super) struct Scenario {
    /// Run the directory workspace under `--parallel 2` (the agent pool) rather
    /// than the single-file plan sequentially.
    pub parallel: bool,
    /// The stream whose lines meet the refusal first: `stdout` or `stderr`.
    pub first: &'static str,
    /// Open the window in which storage refuses the log's writes.
    pub fault: bool,
    /// The agent's exit code.
    pub code: i32,
    /// Whether it writes its declared output.
    pub output: bool,
}

/// The fake agent: before the window, both streams; in it, one line on the
/// `first` stream and one on the other, each once storage has refused the
/// write before it, then heartbeats on both until the run's warning is in
/// `runtime/events.jsonl`; after it, both streams again. It journals any write
/// of its own that fails, and every wait it gives up on.
const AGENT: &str = r#"import json
root = pathlib.Path(__file__).parent
scenario = json.loads((root / 'scenario.json').read_text())
first = scenario['first']
other = 'stderr' if first == 'stdout' else 'stdout'
streams = {'stdout': sys.stdout, 'stderr': sys.stderr}
broken = set()
log_name = 'task-plan.1-work.log'


def note(text):
    append(root / 'journal', text + '\n')


def say(name, text):
    # A pipe closed under the agent is journalled, and the stream goes to the
    # null device, so the agent goes on as one that survives SIGPIPE does.
    if name in broken:
        return False
    try:
        streams[name].write(text + '\n')
        streams[name].flush()
        return True
    except OSError as error:
        note(name + ' write failed: ' + (error.strerror or str(error)))
        broken.add(name)
        os.dup2(os.open(os.devnull, os.O_WRONLY), streams[name].fileno())
        return False


def read(path):
    try:
        return path.read_text(errors='replace')
    except FileNotFoundError:
        return ''


def refusals():
    return read(root / 'fault-hits').count('enospc')


def logged(text):
    return text in read(root / 'runtime' / 'logs' / log_name)


def warned():
    for line in read(root / 'runtime' / 'events.jsonl').splitlines():
        try:
            event = json.loads(line)
        except ValueError:
            continue
        if event.get('event') == 'message' and event.get('level') == 'warn' \
                and log_name in event.get('text', ''):
            return True
    return False


def wait_for(what, ready, beat=lambda: True):
    # What rhei does on its own threads, waited for within the margin. A beat
    # that finds a pipe closed ends the wait: nothing will come then.
    deadline = time.monotonic() + scenario['margin']
    while not ready():
        if not beat():
            note('stopped waiting for ' + what + ': a pipe broke')
            return False
        if time.monotonic() > deadline:
            note('gave up waiting for ' + what)
            return False
        time.sleep(0.01)
    return True


note('start')
for name in ('stdout', 'stderr'):
    say(name, name + ': before the fault')
if scenario['fault']:
    # Only lines read after this point may meet the refusal.
    wait_for('the lines before the fault', lambda: logged('stdout: before the fault\n')
             and logged('stderr: before the fault\n'))
    write(root / 'log-fault-active', 'yes')
    # One line per stream, each held in the window until storage has refused
    # a write for it: every write after a refusal tries the log again.
    say(first, first + ': during the fault ' + '.' * 40)
    wait_for('the refusal on ' + first, lambda: refusals() >= 1)
    say(other, other + ': during the fault ' + '.' * 40)
    wait_for('the refusal on ' + other, lambda: refusals() >= 2)
    beat = lambda: say(first, first + ': heartbeat') and say(other, other + ': heartbeat')
    if wait_for('the warning', warned, beat):
        note('saw the warning while the fault was active')
    os.remove(root / 'log-fault-active')
    note('closed the fault window')
for n in range(1, 4):
    for name in ('stdout', 'stderr'):
        say(name, name + ': after the fault line %02d' % n)
if scenario['output']:
    write(root / 'runtime' / 'report.md', 'The report.\n')
result('Worker finished.\n')
note('exiting %d' % scenario['code'])
sys.exit(scenario['code'])
"#;

const MACHINE: &str = r#"name: agent-log-failure
version: 1
states:
  work:
    initial: true
    description: Work while the log's storage fills and recovers
    agent: mock
    outputs:
      - name: report
        path: runtime/report.md
  done:
    final: true
    description: Done
transitions:
  - { from: work, to: done, description: The report is written }
"#;

pub(super) struct Fixture {
    pub dir: PathBuf,
    scenario: Scenario,
    _temp: TestDir,
}

/// What one run left behind, and everything needed to read a failure of it.
pub(super) struct Outcome {
    pub run: CliRun,
    pub journal: String,
    pub log: String,
    pub hits: String,
}

impl Outcome {
    pub fn describe(&self) -> String {
        format!(
            "--- stdout\n{}\n--- stderr\n{}\n--- the agent's journal\n{}\n--- fault hits\n{}\n\
             --- the agent log\n{}",
            self.run.stdout, self.run.stderr, self.journal, self.hits, self.log
        )
    }
}

impl Fixture {
    pub fn new(scenario: Scenario) -> Self {
        let temp = unique_temp_dir("780-agent-log-failure");
        let dir = if scenario.parallel { temp.join("plan") } else { temp.to_path_buf() };
        if scenario.parallel {
            fs::create_dir_all(dir.join("tasks")).expect("directory workspace task files");
            write_fixture_file(&dir, "index.rhei.md", "# Rhei: Agent log failure\n");
            write_fixture_file(&dir, "tasks/01-target.md", "### Task 1: Work\n**State:** work\n");
        } else {
            write_fixture_file(&dir, "plan.rhei.md", super::agent_reentry_support::PLAN);
        }
        write_fixture_file(&dir, "states.yaml", MACHINE);
        let margin = FIXTURE_MARGIN_DURATION.as_secs() / 2;
        write_fixture_file(
            &dir,
            "scenario.json",
            &serde_json::json!({
                "first": scenario.first,
                "fault": scenario.fault,
                "code": scenario.code,
                "output": scenario.output,
                "margin": margin,
            })
            .to_string(),
        );
        let agent = write_python_agent(&dir, "agent.py", AGENT);
        super::agent_reentry_support::write_settings(&dir, &agent, false);
        Self { dir, scenario, _temp: temp }
    }

    pub fn command(&self) -> std::process::Command {
        let mut cmd = rhei_command(self.dir.join("home"));
        cmd.current_dir(&self.dir)
            .args(["--state-machine", "states.yaml", "run"])
            .arg(if self.scenario.parallel { "." } else { "plan.rhei.md" })
            .args(["--no-tui", "--no-dashboard", "--continue-on-error", "--parallel"])
            .arg(if self.scenario.parallel { "2" } else { "1" });
        cmd
    }

    /// Runs `command` and reads what it left, holding it to the spawn path the
    /// scenario names: the pool for `--parallel 2`, the sequential loop else.
    pub fn finish(&self, mut command: std::process::Command) -> Outcome {
        let run = CliRun::from(&command.output().expect("fixture run"));
        let read = |name: &str| fs::read_to_string(self.dir.join(name)).unwrap_or_default();
        let outcome = Outcome {
            run,
            journal: read("journal"),
            log: String::from_utf8_lossy(&fs::read(self.log()).unwrap_or_default()).into_owned(),
            hits: read("fault-hits"),
        };
        let started = self.events().into_iter().find(|e| e["event"] == "run_started");
        assert_eq!(
            started.as_ref().map(|e| e["parallel"].clone()),
            Some(serde_json::json!(if self.scenario.parallel { 2 } else { 1 })),
            "the run must take the scenario's spawn path\n{}",
            outcome.describe()
        );
        outcome
    }

    pub fn run(&self) -> Outcome {
        self.finish(self.command())
    }

    pub fn log(&self) -> PathBuf {
        self.dir.join("runtime/logs/task-plan.1-work.log")
    }

    // Only the Linux tests call this, `end_record` and `judgment`; every platform
    // compiles them, and its clippy refuses dead code. §REQ-cross-platform.3
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn spawn_record(&self) -> Option<serde_json::Value> {
        let path = self.dir.join("runtime/spawns/task-plan.1-work.json");
        let text = fs::read_to_string(path).ok()?;
        Some(serde_json::from_str(&text).expect("spawn record parses"))
    }

    /// The evidence end record of the agent's one invocation, if it was written.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn end_record(&self) -> Option<serde_json::Value> {
        let evidence = self.dir.join("runtime/evidence");
        let start = records(&evidence, "start").into_iter().find(|r| r["kind"] == "agent")?;
        let id = start["invocation_id"].clone();
        records(&evidence, "end")
            .iter()
            .any(|r| r["invocation_id"] == id)
            .then(|| end_for(&evidence, &start))
    }

    pub fn events(&self) -> Vec<serde_json::Value> {
        fs::read_to_string(self.dir.join("runtime/events.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("run event JSON"))
            .collect()
    }

    /// The `**State:**` the ticket is in now.
    pub fn state(&self) -> String {
        let file = if self.scenario.parallel { "tasks/01-target.md" } else { "plan.rhei.md" };
        let plan = fs::read_to_string(self.dir.join(file)).expect("read the plan");
        plan.split("**State:** ").nth(1).and_then(|rest| rest.lines().next()).unwrap().to_owned()
    }

    /// How the run judged the invocation: its exit status, where the ticket
    /// went, what the spawn record says of it, the verdict the run printed, and
    /// the ticket's row under the run report's Attention.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn judgment(&self, outcome: &Outcome) -> serde_json::Value {
        let record = self.spawn_record();
        let verdict: Vec<&str> = outcome
            .run
            .stderr
            .lines()
            .map(str::trim)
            .filter(|line| line.contains("agent exited") || line.starts_with("halting "))
            .collect();
        let report = fs::read_to_string(self.dir.join("runtime/run-report.md")).unwrap_or_default();
        let attention: Vec<&str> = report
            .split("\n## ")
            .filter(|section| section.starts_with("Attention"))
            .flat_map(str::lines)
            .filter(|line| line.starts_with("| plan.1 "))
            .collect();
        serde_json::json!({
            "rhei exit": outcome.run.status.code(),
            "state": self.state(),
            "spawn record": record.map(|r| serde_json::json!({
                "code": r["code"],
                "ending": r["ending"],
                "attempt_charged": r["attempt_charged"],
            })),
            "verdict": verdict,
            "attention": attention,
        })
    }
}
