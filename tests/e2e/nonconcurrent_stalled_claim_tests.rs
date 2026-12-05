//! A ticket the pass will not spawn holds no non-concurrent state from its
//! siblings (agent-grounds/rhei#813). Under `rhei run --parallel N
//! --continue-on-error`, a ticket that stalled in a serial state - its agent
//! exited 1 with no result, its program's exit matched no edge, its prompt could
//! not be composed - is out of the running for the rest of the pass, so the
//! state goes to the next ticket in it while other workers keep the pass open.
//!
//! Every case is one project member, `plan`, with one ticket per file (a shared
//! task file holds the run to one slot, §FS-rhei-run.2.5): `plan.1`, the long
//! visit in the concurrent `work`, waits (at most [`WAIT`] s) for `plan.3` to
//! start in the serial state and records whether it came; `plan.2` is first in
//! that state and `plan.3` is its sibling; `plan.4` ends at once in `work`, so a
//! refill comes while `plan.1` still runs even when `plan.2` never spawns. A
//! deferral shows as `alone` in what `plan.1` saw, never as a timing.

// §FS-rhei-run.3.6.3 §FS-rhei-run.5.2

use std::fs;
use std::path::{Path, PathBuf};

use super::*;

/// How long the long visit waits for the sibling. Generous for a loaded
/// runner: a fixed run hands the state on within one refill.
const WAIT: u32 = 10;

/// `integrate` (agent) and `merge` (program) leave `concurrent` unset, so each
/// admits one ticket at a time; `work` is concurrent. An exit that is not 0
/// matches no edge out of `merge`.
fn machine(program: &str) -> String {
    format!(
        r#"name: stalled-claim
version: 1
states:
  work: {{ initial: true, concurrent: true, description: Work it, target: "mock:mock:stub" }}
  integrate: {{ description: Integrate it, target: "mock:mock:stub" }}
  merge: {{ description: Merge it, program: {{ command: {program} }}, program_timeout: 60s }}
  done: {{ final: true, description: Done }}
transitions:
  - {{ from: work, to: done }}
  - {{ from: integrate, to: done }}
  - {{ from: merge, to: done, exit_code: 0 }}
"#
    )
}

/// Every spawn, agent or program, appends `<task> <state>` to `starts.log`.
/// `LONG` waits for the line `WATCH` and appends `saw` or `alone` to `long.log`.
/// A ticket in `FAIL` exits 1 with no result on its first attempt.
const STAND_IN: &str = r#"shared = pathlib.Path(SHARED)
task, state = env('RHEI_TASK_ID'), env('RHEI_STATE')
starts = shared / 'starts.log'
append(starts, task + ' ' + state + '\n')
if task == LONG:
    seen = lambda: WATCH in starts.read_text(encoding='utf-8').splitlines()
    until = time.monotonic() + WAIT
    while not seen() and time.monotonic() < until:
        time.sleep(.025)
    append(shared / 'long.log', ('saw' if seen() else 'alone') + '\n')
elif task in FAIL and not (shared / ('failed-' + task)).exists():
    (shared / ('failed-' + task)).touch()
    append(starts, task + ' failed\n')
    sys.exit(1)
result('## Result\n\n' + task + ' finished ' + state + '.\n')
"#;

/// A ticket: its number, its state, and any lines after the state.
type Ticket<'a> = (u32, &'a str, &'a str);

/// A laid project and what its stand-in records.
struct Laid {
    _dir: TestDir,
    root: PathBuf,
    shared: PathBuf,
}

/// What a run printed and what the long visit saw.
struct Ran {
    output: String,
    starts: String,
    long: String,
}

impl Laid {
    /// A project whose members all run under the project root's one machine:
    /// `members` names each with its tickets; `long` waits for `watch`.
    fn lay(
        prefix: &str,
        members: &[(&str, &[Ticket])],
        long: &str,
        watch: &str,
        fail: &[&str],
    ) -> Self {
        let dir = unique_temp_dir(prefix);
        let root = dir.join("project");
        let shared = dir.join("shared");
        fs::create_dir_all(&root).expect("create project");
        fs::create_dir_all(&shared).expect("create shared");
        fs::write(root.join("index.panta.md"), "# Panta: Stalled claim\n").expect("index");
        let quoted = |text: &str| serde_json::to_string(text).expect("quote");
        let fail: Vec<String> = fail.iter().map(|task| quoted(task)).collect();
        let preamble = format!(
            "SHARED = {}\nLONG = {}\nWATCH = {}\nWAIT = {WAIT}\nFAIL = {{{}}}\n",
            quoted(&shared.display().to_string()),
            quoted(long),
            quoted(watch),
            fail.join(", "),
        );
        let stand_in = write_python_agent(&dir, "stand_in.py", &format!("{preamble}{STAND_IN}"));
        let command = fixture_command(&stand_in);
        fs::write(root.join("states.yaml"), machine(&command)).expect("machine");
        for (member, tickets) in members {
            let tasks = root.join(member).join("tasks");
            fs::create_dir_all(&tasks).expect("create member");
            fs::write(root.join(member).join("index.rhei.md"), format!("# Rhei: {member}\n"))
                .expect("member index");
            for (n, state, extra) in *tickets {
                let body =
                    format!("### Task {n}: Ticket {n}\n**State:** {state}\n{extra}\nDo it.\n");
                fs::write(tasks.join(format!("{n:02}.md")), body).expect("ticket");
            }
        }
        write_settings(&root, &command);
        Self { _dir: dir, root, shared }
    }

    fn home(&self) -> PathBuf {
        self.root.parent().expect("project parent").join(".home")
    }

    fn run(&self, extra: &[&str]) -> Ran {
        let mut args = vec!["--no-tui", "--no-dashboard", "--parallel", "8", "--continue-on-error"];
        args.extend_from_slice(extra);
        let run = run_cli_without_machine("run", &self.root, &args);
        let read = |name: &str| fs::read_to_string(self.shared.join(name)).unwrap_or_default();
        let output = format!(
            "exit: {:?}\nstdout:\n{}\nstderr:\n{}",
            run.status.code(),
            run.stdout,
            run.stderr
        );
        Ran { output, starts: read("starts.log"), long: read("long.log") }
    }
}

impl Ran {
    /// `sibling` took `state` while the long visit still ran.
    #[track_caller]
    fn assert_handed_on(&self, sibling: &str, state: &str, why: &str) {
        assert!(
            self.starts.lines().any(|line| line == format!("{sibling} {state}")),
            "{sibling} never ran in {state}; starts:\n{}\n{}",
            self.starts,
            self.output
        );
        assert_eq!(
            self.long.trim(),
            "saw",
            "{sibling} did not take '{state}' while the long visit still ran: {why}, so it \
             started only after that visit ended\nstarts:\n{}\n{}",
            self.starts,
            self.output
        );
    }
}

fn write_settings(root: &Path, command: &str) {
    let settings = root.join(".agent-grounds/rhei");
    fs::create_dir_all(&settings).expect("create settings dir");
    fs::write(
        settings.join("settings.json"),
        format!(
            r#"{{
  "defaults": {{ "agent": "mock", "agent_timeout": "60s" }},
  "agents": {{ "mock": {{ "command": {command}, "stdin_prompt": true, "timeout": "60s" }} }},
  "models": {{ "stub": {{ "provider": "mock", "model": "stub", "default_agent": "mock" }} }}
}}"#
        ),
    )
    .expect("write settings");
}

/// The long visit, the first ticket in `state` with `extra`, its sibling, and the quick visit.
fn queue<'a>(state: &'a str, extra: &'a str) -> [Ticket<'a>; 4] {
    [(1, "work", ""), (2, state, extra), (3, state, ""), (4, "work", "")]
}

fn lay_queue(prefix: &str, state: &str, extra: &str, fail: &[&str]) -> Laid {
    let tickets = queue(state, extra);
    Laid::lay(prefix, &[("plan", &tickets)], "plan.1", &format!("plan.3 {state}"), fail)
}

/// `plan.2`'s agent exits 1 with no result: the refill its exit triggers hands
/// `integrate` to `plan.3`. §FS-rhei-run.3.6.3
#[test]
#[ignore = "red until #813: a stalled agent ticket keeps its serial state's claim on every refill; implement removes this"]
fn a_stalled_agent_ticket_leaves_its_serial_state_to_the_next_sibling() {
    let laid = lay_queue("stalled-claim-agent", "integrate", "", &["plan.2"]);
    let ran = laid.run(&[]);
    assert!(ran.starts.contains("plan.2 failed"), "plan.2 should stall first\n{}", ran.output);
    ran.assert_handed_on(
        "plan.3",
        "integrate",
        "plan.2 stalled and took the state's one claim on every refill",
    );
}

/// `plan.2`'s program exits 1, which no edge matches: the same for a program
/// state. §FS-rhei-run.3.6.3
#[test]
#[ignore = "red until #813: a stalled program ticket keeps its serial state's claim on every refill; implement removes this"]
fn a_stalled_program_ticket_leaves_its_serial_state_to_the_next_sibling() {
    let laid = lay_queue("stalled-claim-program", "merge", "", &["plan.2"]);
    let ran = laid.run(&[]);
    assert!(ran.starts.contains("plan.2 failed"), "plan.2 should stall first\n{}", ran.output);
    ran.assert_handed_on(
        "plan.3",
        "merge",
        "plan.2 stalled and took the state's one claim on every refill",
    );
}

/// `plan.2` consumes an export its finished producer never wrote, so its prompt
/// cannot be composed: the refill `plan.4`'s exit triggers passes it over and
/// hands `integrate` to `plan.3`. §FS-rhei-run.3.6.3
#[test]
#[ignore = "red until #813: an unpromptable ticket takes its serial state's claim on every refill; implement removes this"]
fn an_unpromptable_ticket_leaves_its_serial_state_to_the_next_sibling() {
    let unpromptable = "**Prior:** Task 9\n**Consumes:** 9:api-contract\n";
    let mut tickets = queue("integrate", unpromptable).to_vec();
    tickets.push((9, "done", "**Provides:** api-contract\n"));
    let laid = Laid::lay(
        "stalled-claim-unpromptable",
        &[("plan", &tickets)],
        "plan.1",
        "plan.3 integrate",
        &[],
    );
    let ran = laid.run(&[]);
    assert!(
        ran.output.contains("plan.2 cannot be prompted"),
        "plan.2 should be unpromptable\n{}",
        ran.output
    );
    ran.assert_handed_on(
        "plan.3",
        "integrate",
        "plan.2's prompt cannot be composed and it took the claim again",
    );
}

/// Control: `plan.2` succeeds, and the refill its exit triggers already hands
/// `integrate` to `plan.3` within the pass. §FS-rhei-run.5.2
#[test]
fn a_finished_agent_ticket_hands_its_serial_state_to_the_next_sibling() {
    let laid = lay_queue("stalled-claim-agent-control", "integrate", "", &[]);
    let ran = laid.run(&[]);
    assert!(
        ran.output.contains("4/4 tasks in terminal state"),
        "every ticket finishes\n{}",
        ran.output
    );
    ran.assert_handed_on("plan.3", "integrate", "even with no stall the state was not handed on");
}

/// Control: the same for the program state. §FS-rhei-run.5.2
#[test]
fn a_finished_program_ticket_hands_its_serial_state_to_the_next_sibling() {
    let laid = lay_queue("stalled-claim-program-control", "merge", "", &[]);
    let ran = laid.run(&[]);
    assert!(
        ran.output.contains("4/4 tasks in terminal state"),
        "every ticket finishes\n{}",
        ran.output
    );
    ran.assert_handed_on("plan.3", "merge", "even with no stall the state was not handed on");
}

/// A strict run refuses `a.1` as it spawns: it took `integrate`'s claim for
/// that admission, and the next refill - the one `b.4`'s exit triggers - hands
/// the state to `b.3` of the other rhei under the same machine.
/// §FS-rhei-run.3.6.3 §FS-rhei-seal.8.4
#[test]
fn a_strict_refusal_at_spawn_leaves_its_serial_state_to_the_next_refill() {
    let laid = Laid::lay(
        "stalled-claim-strict",
        &[
            ("a", &[(1, "integrate", "")]),
            ("b", &[(1, "work", ""), (3, "integrate", ""), (4, "work", "")]),
        ],
        "b.1",
        "b.3 integrate",
        &[],
    );
    let rhei = |args: &[&str]| {
        let out =
            rhei_command(laid.home()).current_dir(&laid.root).args(args).output().expect("rhei");
        assert!(out.status.success(), "rhei {args:?}\nstderr:\n{}", stderr(&out));
    };
    // Both rheis share the root's machine; only `b` accepts the change to it.
    rhei(&["seal", "."]);
    let machine = laid.root.join("states.yaml");
    let text = fs::read_to_string(&machine).expect("machine");
    fs::write(&machine, text + "# changed after the seal\n").expect("change machine");
    rhei(&["seal", ".", "--rhei", "b"]);

    let ran = laid.run(&["--strict-inputs"]);
    assert!(ran.output.contains("a.1 was not started"), "a.1 should be refused\n{}", ran.output);
    ran.assert_handed_on("b.3", "integrate", "a.1 was refused and still held the claim");
}
