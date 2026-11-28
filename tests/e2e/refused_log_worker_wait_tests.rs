//! A spawn refused over a taken log name, freed while another worker is in
//! flight, is spawned beside that worker (agent-grounds/rhei#779).
//!
//! Ticket 1 in `win` runs until the test lets it finish; ticket 2 in `frame`
//! finds its log name taken by a file no spawn record accounts for, so its
//! spawn is refused and the refusal's help says to move the file away. The pool
//! used to block on its workers until one ended, so the move went unseen and
//! ticket 2 waited for ticket 1 however long it ran. §FS-rhei-run.3.6.2
//! §FS-rhei-run.5

use super::provider_limit_support::*;
use super::provider_wait_quiet_support::*;
use super::*;
use std::thread;
use std::time::{Duration, Instant};

/// The refusal of a log name no spawn record accounts for. §FS-rhei-agents.8.1
const REFUSED: &str = "exists and no spawn record accounts for it";

/// How long the pool gets, after the move, to spawn ticket 2 beside ticket 1:
/// ten of the one-second re-reads, so a slow runner cannot flake it.
const SPAWN_BOUND: Duration = Duration::from_secs(10);

/// Two concurrent agent states, one ticket ready in each.
const MACHINE: &str = r#"name: refused-log-worker-wait
version: 1
states:
  win:
    initial: true
    target: mock:mock:alpha
    concurrent: true
  frame:
    target: mock:mock:beta
    concurrent: true
  done:
    final: true
transitions:
  - { from: win, to: done }
  - { from: frame, to: done }
"#;

const TASKS: &[(&str, &str)] = &[
    ("01.md", "### Task 1: The long visit beside it\n**State:** win\n"),
    ("02.md", "### Task 2: The visit whose log a killed run left behind\n**State:** frame\n"),
];

/// Every start appends to `<local>-starts`; ticket 1 then runs until
/// `finish-1` exists, ticket 2 finishes at once.
const AGENT: &str = r#"root = pathlib.Path(env('RHEI_ROOT'))
local = env('RHEI_TASK_ID_LOCAL')
append(root / (local + '-starts'), env('RHEI_ATTEMPT') + '\n')
if local == '1':
    await_marker(root / 'finish-1')
result('## Result\n\nDone.\n')
"#;

/// What the run printed on both of its streams so far.
fn printed(fixture: &ProviderFixture) -> String {
    format!(
        "{}\n{}",
        stdout_from_file(fixture.dir.join("run.stdout")),
        stderr_from_file(fixture.dir.join("run.stderr"))
    )
}

/// The issue's own case: the operator moves the file away as the help says,
/// and the live run spawns ticket 2 beside ticket 1 within a few re-reads,
/// having printed the refusal once and opened no pass while it waited.
/// §FS-rhei-run.3.6.2
#[test]
#[ignore = "red until #779: refused log name not re-read while a worker is in flight; implement removes this"]
fn a_refused_log_name_freed_during_a_worker_wait_spawns_beside_the_worker() {
    let fixture = ProviderFixture::new("refused-log-worker-wait", TASKS, MACHINE, AGENT);
    let logs = fixture.root.join("runtime/logs");
    fs::create_dir_all(&logs).unwrap();
    let stray = logs.join("task-workspace.2-frame-mock-mock-beta.log");
    fs::write(&stray, "left by a killed run\n").unwrap();
    let mut run = start_text_run(&fixture, "run", &["--parallel", "3"]);
    let starts_1 = fixture.root.join("1-starts");
    let starts_2 = fixture.root.join("2-starts");
    wait_for("ticket 2's spawn to be refused and ticket 1 to start", &mut run, || {
        printed(&fixture).contains(REFUSED) && line_count(&starts_1) >= 1
    });

    // While the name is still taken the wait is silent. §FS-rhei-run.3.6.2
    let passes = pass_headers(&stdout_from_file(fixture.dir.join("run.stdout")));
    thread::sleep(QUIET_WINDOW);
    let quiet = printed(&fixture);
    let quiet_passes = pass_headers(&stdout_from_file(fixture.dir.join("run.stdout")));

    fs::rename(&stray, fixture.dir.join("moved-away.log")).unwrap();
    let moved = Instant::now();
    while line_count(&starts_2) == 0 && moved.elapsed() < SPAWN_BOUND {
        thread::sleep(Duration::from_millis(25));
    }
    let spawned_beside = line_count(&starts_2) >= 1;
    let waited = moved.elapsed();
    let before_end = printed(&fixture);
    // Let ticket 1 end either way, so a red run finishes rather than hangs.
    fs::write(fixture.root.join("finish-1"), "go").unwrap();
    let status = run.wait_for_exit("the run to finish both tickets");
    let text = printed(&fixture);

    assert!(
        spawned_beside,
        "ticket 2 was not spawned within {SPAWN_BOUND:?} of its log name being moved away, \
         while ticket 1 was still in flight: the live run did not re-read the refused name \
         (it started {} time(s) only after ticket 1 ended); it printed before ticket 1 \
         ended:\n{before_end}",
        line_count(&starts_2)
    );
    assert_eq!(line_count(&starts_1), 1, "ticket 1 started once and was still running");
    assert!(
        quiet.matches(REFUSED).count() == 1 && quiet_passes == passes,
        "while the name was taken the run should print the refusal once and open no pass; \
         it opened {} pass(es) in {QUIET_WINDOW:?} and printed:\n{quiet}",
        quiet_passes - passes
    );
    assert_eq!(
        text.matches(REFUSED).count(),
        1,
        "the refusal is printed once for the whole run (spawned {waited:?} after the move); \
         it printed:\n{text}"
    );
    assert_eq!(status.code(), Some(0), "both tickets finish; it printed:\n{text}");
    assert_eq!(markdown_text(&fixture.root).matches("**State:** done").count(), 2, "{text}");
}
