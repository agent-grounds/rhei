//! agent-grounds/rhei#896: a poll whose last attempt answers with a code its
//! own exact edge names takes that edge wherever the condition-only exhaustion
//! edge is declared, and the exhaustion edge catches only the exits with no
//! route of their own.
//!
//! The machine is the ticket's: a self-loop on 75, an exact edge for the
//! answer, an `exit_code: 0` edge for a finished check, and the recommended
//! exhaustion edge. Each case runs `rhei run` to the end, so the routing is read
//! back from the state the ticket lands in.

// §FS-rhei-programs.3.2.1 §FS-rhei-states.2.2 §FS-rhei-programs.3.2

use std::fs;
use std::path::{Path, PathBuf};

use super::*;

const PLAN: &str =
    "# Rhei: Hand-off\n\n## Tasks\n\n### Task 1: Wait for the answer\n**State:** preflight\n";

const GIVE_UP: &str = "  - { from: preflight, to: blocked, \
     condition: pollAttempts >= pollMaxAttempts, description: Polling gave up }";
const ANSWERED: &str =
    "  - { from: preflight, to: decide, exit_code: 22, description: The hand-off answered }";
const FINISHED: &str =
    "  - { from: preflight, to: done, exit_code: 0, description: The check finished }";
const ASK_AGAIN: &str =
    "  - { from: preflight, to: preflight, exit_code: 75, description: Not yet }";

/// The ticket's order: the exhaustion edge before the exact edges.
const GIVE_UP_FIRST: [&str; 4] = [GIVE_UP, ANSWERED, FINISHED, ASK_AGAIN];
/// The control order: the exhaustion edge after them.
const GIVE_UP_LAST: [&str; 4] = [ANSWERED, FINISHED, ASK_AGAIN, GIVE_UP];

const MAX_ATTEMPTS: usize = 3;

/// Exits 75 until the last attempt, which exits 22: the hand-off answered late.
const ANSWERS_22_LAST: &str = "sys.exit([75, 75, 22][attempt - 1])\n";

/// Exits 75 until the last attempt, which writes its result and exits 0.
const FINISHES_0_LAST: &str =
    "if attempt == 3:\n    result('the hand-off answered\\n')\n    sys.exit(0)\nsys.exit(75)\n";

/// Exits 75 on every attempt: nothing ever answered.
const NEVER_ANSWERS: &str = "sys.exit(75)\n";

/// `decide` as the ticket's machine declares it.
const DECIDE: &str = "  decide: { final: true, description: The last attempt answered }";
/// `decide` requiring an input the hand-off never writes, so it refuses entry.
const DECIDE_NEEDS_ANSWER: &str = "  decide:
    final: true
    description: The last attempt answered
    inputs:
      - { name: answer, path: runtime/answer.md, description: The hand-off's answer }";

fn hand_off_machine(script: &Path, decide: &str, edges: &[&str]) -> String {
    let command = fixture_command(script);
    let edges = edges.join("\n");
    format!(
        r#"name: poll-last-answers
version: 1
states:
  preflight:
    initial: true
    description: Poll until the hand-off answers
    program:
      command: {command}
    program_timeout: 30s
    poll: {{ interval: 0s, max_attempts: {MAX_ATTEMPTS} }}
{decide}
  done: {{ final: true, description: The check finished }}
  blocked: {{ final: true, description: Polling gave up }}
transitions:
{edges}
"#
    )
}

/// `body` runs with `attempt` set to this attempt's 1-based number, counted in
/// a file beside the script so the count survives the attempts.
fn counted_program(dir: &Path, body: &str) -> PathBuf {
    write_python_agent(
        dir,
        "poll.py",
        &format!(
            "attempts = pathlib.Path(__file__).parent / 'attempts.txt'\n\
             attempt = len(attempts.read_text().splitlines()) + 1 if attempts.exists() else 1\n\
             append(attempts, 'ran\\n')\n\
             {body}"
        ),
    )
}

/// One run of the hand-off to the end, and what it left behind.
struct HandOff {
    dir: TestDir,
    plan: PathBuf,
    machine: PathBuf,
}

impl HandOff {
    fn run(prefix: &str, body: &str, edges: &[&str]) -> Self {
        let (run, out) = Self::start(prefix, body, DECIDE, edges);
        assert_success(&out);
        run
    }

    /// The same run with `decide` declared as given, and whatever it exited with.
    fn start(prefix: &str, body: &str, decide: &str, edges: &[&str]) -> (Self, CliRun) {
        let dir = unique_temp_dir(prefix);
        let script = counted_program(&dir, body);
        let plan = write_fixture_file(&dir, "plan.rhei.md", PLAN);
        let machine =
            write_fixture_file(&dir, "states.yaml", &hand_off_machine(&script, decide, edges));
        let out = run_cli("run", &plan, &machine, &["--no-tui", "--no-callbacks"]);
        let attempts = fs::read_to_string(dir.join("attempts.txt"))
            .map(|text| text.lines().count())
            .unwrap_or(0);
        assert_eq!(attempts, MAX_ATTEMPTS, "the program answers on the last attempt");
        (Self { dir, plan, machine }, out)
    }

    fn lands_on(&self, state: &str) {
        assert_task_state(&self.plan, &self.machine, "1", state);
    }

    fn result(&self) -> String {
        fs::read_to_string(self.dir.join("runtime/results/plan.1.md")).unwrap_or_default()
    }
}

/// The ticket: the last attempt answers 22, which has an exact edge to
/// `decide`, and the exhaustion edge declared first took the ticket to
/// `blocked` anyway. The spent budget still ended the state, so the engine's
/// entry still names it, as it does for the control order.
// §FS-rhei-programs.3.2.1 §FS-rhei-run.5.1
#[test]
fn a_last_answer_with_an_exact_edge_reaches_it_with_the_exhaustion_edge_declared_first() {
    let run = HandOff::run("poll-last-answer-22-first", ANSWERS_22_LAST, &GIVE_UP_FIRST);

    run.lands_on("decide");
    let result = run.result();
    assert!(
        result.contains("poll budget for state 'preflight' is exhausted (3/3 attempts)")
            && result.contains("exited 22"),
        "the spent budget's entry is unchanged: {result}"
    );
}

/// The same answer as exit 0 through an `exit_code: 0` edge into a final
/// state. The program writes its result, since that route owes one, and the
/// engine adds nothing to it.
// §FS-rhei-programs.3.2.1 §FS-rhei-programs.3.2
#[test]
fn a_last_answer_of_0_reaches_its_own_edge_with_the_exhaustion_edge_declared_first() {
    let run = HandOff::run("poll-last-answer-0-first", FINISHES_0_LAST, &GIVE_UP_FIRST);

    run.lands_on("done");
    let result = run.result();
    assert!(result.contains("the hand-off answered"), "the program's result stands: {result}");
    assert!(!result.contains("`rhei run`:"), "the engine adds nothing: {result}");
}

/// The control order routes both answers today, and the same account is read
/// back. It guards the change: the fix must not lose the order that works.
// §FS-rhei-programs.3.2.1
#[test]
fn a_last_answer_reaches_its_own_edge_with_the_exhaustion_edge_declared_last() {
    let answered = HandOff::run("poll-last-answer-22-last", ANSWERS_22_LAST, &GIVE_UP_LAST);
    answered.lands_on("decide");
    let result = answered.result();
    assert!(
        result.contains("poll budget for state 'preflight' is exhausted (3/3 attempts)")
            && result.contains("exited 22"),
        "the spent budget's entry names the budget: {result}"
    );

    let finished = HandOff::run("poll-last-answer-0-last", FINISHES_0_LAST, &GIVE_UP_LAST);
    finished.lands_on("done");
    let result = finished.result();
    assert!(result.contains("the hand-off answered"), "the program's result stands: {result}");
    assert!(!result.contains("`rhei run`:"), "the engine adds nothing: {result}");
}

/// A last attempt that answers 75 again has no route of its own: 75's only
/// exact edge is the self-loop the spent budget refuses. So the exhaustion edge
/// declared first still takes it. It guards the change against a fix that drops
/// the exhaustion edge whenever any exact rule matches.
// §FS-rhei-programs.3.2.1 §FS-rhei-states.2.2
#[test]
fn a_last_attempt_that_never_answered_takes_the_exhaustion_edge_declared_first() {
    let run = HandOff::run("poll-last-answer-75-first", NEVER_ANSWERS, &GIVE_UP_FIRST);

    run.lands_on("blocked");
}

/// The answer's exact edge leads to a `decide` that lacks a required input.
/// Selection does not weigh inputs, so the exact edge still outranks the
/// exhaustion edge, and the refused entry halts the ticket in the poll state on
/// that edge, naming the input, rather than giving up through `blocked`. The
/// control order halts the same way.
// §FS-rhei-programs.3.2.1 §FS-rhei-errors.1.5.2
#[test]
fn a_last_answer_whose_destination_lacks_an_input_halts_on_its_exact_edge_in_either_order() {
    for (prefix, edges) in [
        ("poll-last-answer-no-input-first", GIVE_UP_FIRST),
        ("poll-last-answer-no-input-last", GIVE_UP_LAST),
    ] {
        let (run, out) = HandOff::start(prefix, ANSWERS_22_LAST, DECIDE_NEEDS_ANSWER, &edges);

        assert!(!out.status.success(), "the refused entry halts the run: {}", out.stderr);
        run.lands_on("preflight");
        assert!(
            out.stderr.contains("cannot enter state decide")
                && out.stderr.contains("Missing required input artifact: answer"),
            "the refusal names the exact edge's destination and its input: {}",
            out.stderr
        );
    }
}
