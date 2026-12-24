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

fn hand_off_machine(script: &Path, edges: &[&str]) -> String {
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
  decide: {{ final: true, description: The last attempt answered }}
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
        let dir = unique_temp_dir(prefix);
        let script = counted_program(&dir, body);
        let plan = write_fixture_file(&dir, "plan.rhei.md", PLAN);
        let machine = write_fixture_file(&dir, "states.yaml", &hand_off_machine(&script, edges));
        assert_success(&run_cli("run", &plan, &machine, &["--no-tui", "--no-callbacks"]));
        let attempts = fs::read_to_string(dir.join("attempts.txt"))
            .map(|text| text.lines().count())
            .unwrap_or(0);
        assert_eq!(attempts, MAX_ATTEMPTS, "the program answers on the last attempt");
        Self { dir, plan, machine }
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
#[ignore = "red until #896: the exhaustion edge declared first takes the last attempt's exit 22 \
            to 'blocked' instead of its exact edge to 'decide'; implement removes this"]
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
#[ignore = "red until #896: the exhaustion edge declared first takes the last attempt's exit 0 \
            to 'blocked' instead of its exit_code: 0 edge to 'done'; implement removes this"]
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
