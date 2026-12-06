//! The harness the supervisor-rewrite scenarios share: the chain of
//! `examples/subtree-supervision/`, copied into a workspace `ss` so its tasks
//! are `ss.1`, `ss.1.1`, … as in the specification's examples, and one scripted
//! mock whose supervisor does, on the visit and attempt a scenario names, the
//! edit that scenario is about. Every other step writes what its state declares
//! and its result, so a scenario runs the whole chain to its end.
//!
//! A supervising visit may rewrite the title and body of a step nothing had
//! acted on; the run puts back what a supervisor may not change.
//! §FS-rhei-supervisor-rewrite

use std::fs;
use std::path::PathBuf;

use super::worker_edit_revert_support::{journal_in, meta_value, portable};
use super::*;

/// The example's task file, under the workspace.
pub const TASK_FILE: &str = "tasks/01-harden-the-parser.md";

/// The title and body the ticket rewrites `1.2` to.
pub const LEXER_TITLE: &str = "Make the lexer reject an unterminated string";
pub const LEXER_BODY: &str =
    "Return a diagnostic instead of panicking. The parser needs no change.";

/// The help line every put-back prints. §FS-rhei-supervisor-rewrite.10
pub const PUT_BACK_HELP: &str = "help: rewrite only the title and body of a step marked (untouched); keep every heading id, **State:**, **Prior:** and **Assignee:** line as it is";

/// Which machine the chain runs under.
#[derive(Clone, Copy, Debug)]
pub enum Machine {
    /// The example's own machine: no state reads the brief as an input.
    Example,
    /// The example's machine with `fix` declaring the brief as a required
    /// `{task_id}` input, so a brief is evidence. §FS-rhei-supervisor-rewrite.3
    BriefDeclared,
}

/// One mock for every state. `# SUPERVISOR` is replaced by the scenario's
/// supervisor action, `# UNRELATED` by what `ss.2` does, where there is one,
/// and `# OBSERVER` by what every spawn does first, where a scenario says.
const AGENT: &str = r#"import subprocess

RHEI_BIN = __RHEI_BIN__
here = pathlib.Path(__file__).parent
root = pathlib.Path(env('RHEI_ROOT'))
task = env('RHEI_TASK_ID')
state = env('RHEI_STATE')
visit = int(env('RHEI_VISIT_COUNT', '1'))
attempt = int(env('RHEI_ATTEMPT', '1'))
append(here / 'spawns.log', '{} {} visit={} attempt={}\n'.format(task, state, visit, attempt))
write(here / 'prompts' / '{}-{}-{}.md'.format(task, visit, attempt), agent_prompt())
plan = root / 'tasks' / '01-harden-the-parser.md'
HEADING = re.compile(r'^(#{3,6}) (\w+) ([0-9.]+): (.*)$')


def read():
    with plan.open(encoding='utf-8', newline='') as handle:
        return handle.read()


def span(lines, local):
    start = None
    for index, line in enumerate(lines):
        match = HEADING.match(line.rstrip('\r\n'))
        if match and start is None and match.group(3) == local:
            start = index
        elif match and start is not None:
            return start, index
    if start is None:
        sys.exit('no section for {}'.format(local))
    return start, len(lines)


def rewrite(local, title, body):
    """A new title and body under the same heading id and metadata lines."""
    lines = read().splitlines(keepends=True)
    start, end = span(lines, local)
    match = HEADING.match(lines[start].rstrip('\r\n'))
    meta = []
    for line in lines[start + 1:end]:
        if not line.startswith('**'):
            break
        meta.append(line)
    heading = '{} {} {}: {}\n'.format(match.group(1), match.group(2), local, title)
    lines[start:end] = [heading] + meta + ['\n', body + '\n', '\n']
    write(plan, ''.join(lines))


def replace_in(local, old, new):
    lines = read().splitlines(keepends=True)
    start, end = span(lines, local)
    section = ''.join(lines[start:end])
    if section.count(old) != 1:
        sys.exit('expected one {!r} in {}:\n{}'.format(old, local, section))
    lines[start:end] = [section.replace(old, new)]
    write(plan, ''.join(lines))


def delete(local):
    lines = read().splitlines(keepends=True)
    start, end = span(lines, local)
    del lines[start:end]
    write(plan, ''.join(lines))


def append_text(text):
    write(plan, read() + text)


def rhei(*args):
    done = subprocess.run(
        [RHEI_BIN, '--state-machine', str(root / 'states.yaml')] + list(args),
        capture_output=True, text=True, encoding='utf-8',
    )
    append(here / 'rhei-calls.log', '{}\nexit {}\n{}{}\n'.format(
        ' '.join(args), done.returncode, done.stdout, done.stderr))
    if done.returncode != 0:
        sys.exit('rhei {} failed: {}'.format(args[0], done.stderr))


def cancel(local, source):
    rhei('transition', str(root), '--task', 'ss.' + local, '--from', source, '--to',
         'cancelled', '--result', 'made unnecessary', '--supervisor', task, '--no-callbacks')


def brief(local, text):
    write(root / 'runtime' / 'supervise' / 'ss.{}.md'.format(local), text)


def left():
    """What the visit left in its task file, for the scenario to read lines from."""
    write(here / 'left-{}-{}.md'.format(visit, attempt), read())


def observe():
    """The plan and `rhei list` as this spawn found them."""
    write(here / 'observed-{}-{}-{}.md'.format(task, visit, attempt), read())
    rhei('list', str(root))


def children_closed():
    states = re.findall(r'^\*\*State:\*\* (\S+)', read(), re.MULTILINE)[1:]
    return all(s in ('completed', 'cancelled') for s in states)


# OBSERVER
if task == 'ss.1':
    # SUPERVISOR
    left()
    if children_closed():
        result('## Result\n\nEvery step is closed.\n')
    sys.exit(0)
if task == 'ss.2':
    # UNRELATED
    result('## Result\n\nTask ss.2 did its unrelated work.\n')
    sys.exit(0)
if state.startswith('review'):
    write(root / 'runtime' / 'review' / (task + '.md'), 'Findings from {}.\n'.format(task))
result('## Result\n\nTask {} finished {}.\n'.format(task, state))
"#;

/// A task outside the supervisor's subtree, in a file of its own.
const UNRELATED: &str = "### Task 2: Unrelated work\n**State:** fix\n\nDoes something else.\n";

pub struct Chain {
    pub dir: TestDir,
    pub ws: PathBuf,
    pub machine: PathBuf,
}

pub struct Ran {
    pub run: CliRun,
}

impl Ran {
    pub fn output(&self) -> String {
        format!("stdout:\n{}\nstderr:\n{}", self.run.stdout, self.run.stderr)
    }

    /// Both streams, with Windows path separators read as `/`.
    pub fn combined(&self) -> String {
        portable(&format!("{}{}", self.run.stdout, self.run.stderr))
    }
}

/// The example's machine, as `machine` asks for it.
fn machine_text(machine: Machine) -> String {
    let text = fs::read_to_string(repo_root().join("examples/subtree-supervision/states.yaml"))
        .expect("read the example machine");
    match machine {
        Machine::Example => text,
        Machine::BriefDeclared => {
            let state = text.find("\n  fix:\n").expect("the example declares `fix`");
            let agent = "    agent: mock\n";
            let at =
                state + text[state..].find(agent).expect("`fix` names its agent") + agent.len();
            let input =
                "    inputs:\n      - name: brief\n        path: runtime/supervise/{task_id}.md\n";
            format!("{}{input}{}", &text[..at], &text[at..])
        }
    }
}

impl Chain {
    /// The example chain, with `supervisor` as the supervisor's action.
    pub fn new(name: &str, machine: Machine, supervisor: &str) -> Self {
        Self::build(name, machine, supervisor, None, "")
    }

    /// The chain beside an unrelated `Task 2`, which does `unrelated`.
    pub fn with_unrelated(name: &str, supervisor: &str, unrelated: &str) -> Self {
        Self::build(name, Machine::Example, supervisor, Some(unrelated), "")
    }

    /// The example chain, whose every spawn first does `observer`.
    pub fn observing(name: &str, supervisor: &str, observer: &str) -> Self {
        Self::build(name, Machine::Example, supervisor, None, observer)
    }

    /// What [`Chain::observing`]'s `observe()` kept of `task`'s spawn: the plan's
    /// task file, and every `rhei` call the mock made, `rhei list` among them.
    pub fn observed(&self, task: &str, visit: u32, attempt: u32) -> (String, String) {
        let plan = self.dir.join(format!("observed-{task}-{visit}-{attempt}.md"));
        let plan = fs::read_to_string(&plan)
            .unwrap_or_else(|_| panic!("{task} was not observed at {}", plan.display()));
        (plan, fs::read_to_string(self.dir.join("rhei-calls.log")).unwrap_or_default())
    }

    fn build(
        name: &str,
        machine: Machine,
        supervisor: &str,
        unrelated: Option<&str>,
        observer: &str,
    ) -> Self {
        let dir = unique_temp_dir(&format!("supervisor-rewrite-{name}"));
        let ws = dir.join("ss");
        let example = repo_root().join("examples/subtree-supervision");
        fs::create_dir_all(ws.join("tasks")).expect("create the workspace");
        for file in ["index.rhei.md", TASK_FILE] {
            fs::copy(example.join(file), ws.join(file)).expect("copy the example chain");
        }
        if unrelated.is_some() {
            fs::write(ws.join("tasks/02-unrelated.md"), UNRELATED).expect("write Task 2");
        }
        let machine = write_fixture_file(&ws, "states.yaml", &machine_text(machine));
        let rhei_bin =
            serde_json::to_string(&rhei_binary().to_string_lossy()).expect("binary path json");
        let body = AGENT
            .replace("__RHEI_BIN__", &rhei_bin)
            .replace("    # SUPERVISOR", &indent(supervisor))
            .replace("    # UNRELATED", &indent(unrelated.unwrap_or("pass")))
            .replace("# OBSERVER", observer);
        let script = write_python_agent(&dir, "mock-agent.py", &body);
        let settings = ws.join(".agent-grounds/rhei");
        fs::create_dir_all(&settings).expect("create the settings directory");
        fs::write(
            settings.join("settings.json"),
            format!(
                r#"{{
  "defaults": {{ "agent": "mock", "agent_timeout": "30s" }},
  "agents": {{ "mock": {{ "command": {}, "prompt_flag": "--prompt", "timeout": "30s" }} }}
}}"#,
                fixture_command(&script)
            ),
        )
        .expect("write settings");
        Chain { dir, ws, machine }
    }

    pub fn run(&self, flags: &[&str]) -> Ran {
        let mut args = vec!["--no-tui", "--no-callbacks"];
        args.extend_from_slice(flags);
        Ran { run: run_cli("run", &self.ws, &self.machine, &args) }
    }

    pub fn cli(&self, verb: &str, args: &[&str]) -> CliRun {
        run_cli(verb, &self.ws, &self.machine, args)
    }

    /// The task file as the run left it.
    pub fn file(&self) -> String {
        fs::read_to_string(self.ws.join(TASK_FILE)).expect("read the task file")
    }

    /// The section of `local` in `text`: its heading and the lines up to the
    /// next task heading of any depth. §FS-rhei-supervisor-rewrite.4
    pub fn section_in(text: &str, local: &str) -> Option<String> {
        let lines: Vec<&str> = text.split_inclusive('\n').collect();
        let start = lines.iter().position(|line| heading_id(line) == Some(local))?;
        let end = lines[start + 1..]
            .iter()
            .position(|line| heading_id(line).is_some())
            .map_or(lines.len(), |offset| start + 1 + offset);
        Some(lines[start..end].concat())
    }

    pub fn section(&self, local: &str) -> String {
        Self::section_in(&self.file(), local)
            .unwrap_or_else(|| panic!("no section for {local} in:\n{}", self.file()))
    }

    /// The 1-based line of `local`'s heading in what the supervisor left on
    /// `visit`'s `attempt`.
    pub fn heading_line_left(&self, visit: u32, attempt: u32, local: &str) -> usize {
        let path = self.dir.join(format!("left-{visit}-{attempt}.md"));
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("the supervisor left {}", path.display()));
        text.lines()
            .position(|line| heading_id(line) == Some(local))
            .map(|index| index + 1)
            .unwrap_or_else(|| panic!("no heading for {local} in:\n{text}"))
    }

    pub fn prompt(&self, task: &str, visit: u32, attempt: u32) -> String {
        let path = self.dir.join(format!("prompts/{task}-{visit}-{attempt}.md"));
        fs::read_to_string(&path).unwrap_or_else(|_| panic!("no prompt at {}", path.display()))
    }

    /// The `<task> <state> visit=<n> attempt=<n>` lines the mock logged, in order.
    pub fn spawns(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join("spawns.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    pub fn journal(&self) -> String {
        journal_in(&self.ws)
    }

    /// The `reverted=` values the journal records for the supervisor.
    pub fn supervisor_reverts(&self) -> Vec<String> {
        self.journal()
            .lines()
            .filter(|line| line.split_whitespace().nth(1) == Some("ss.1"))
            .filter_map(|line| meta_value(line, "reverted"))
            .collect()
    }

    pub fn runtime_file(&self, relative: &str) -> String {
        fs::read_to_string(self.ws.join(relative))
            .unwrap_or_else(|_| panic!("no runtime file {relative}"))
    }
}

/// The id of a task heading line, `#### Task 1.2: …` → `1.2`, read as the
/// parser reads one: indented, or with any whitespace between its words.
fn heading_id(line: &str) -> Option<&str> {
    let mut words = line.split_whitespace();
    let hashes = words.next()?;
    if !(3..=6).contains(&hashes.len()) || hashes.chars().any(|c| c != '#') {
        return None;
    }
    words.next().filter(|kind| kind.chars().all(char::is_alphabetic))?;
    let id = words.next()?.strip_suffix(':')?;
    id.chars().all(|c| c.is_ascii_digit() || c == '.').then_some(id)
}

/// `code` indented into the branch it replaces the marker of.
fn indent(code: &str) -> String {
    code.lines().map(|line| format!("    {line}")).collect::<Vec<_>>().join("\n")
}

/// The supervisor's spawn record for `visit`'s first attempt.
pub fn supervisor_record(chain: &Chain, visit: u32) -> serde_json::Value {
    let name = if visit == 1 {
        "task-ss.1-supervising.json".to_string()
    } else {
        format!("task-ss.1-supervising-{visit}.json")
    };
    let text = chain.runtime_file(&format!("runtime/spawns/{name}"));
    serde_json::from_str(&text).expect("a spawn record is JSON")
}
