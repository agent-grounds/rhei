//! A free slot in a live `rhei run --parallel 2` takes work that became ready
//! while another worker is still in flight, without waiting for that worker to
//! exit (agent-grounds/rhei#781, agent-grounds/rhei#779).
//!
//! Ticket 1 is the long visit: its stand-in agent stays inside `slow` while
//! `hold-slow` exists beside the fixture, so it cannot end while a case watches.
//! Ticket 2 becomes ready in the other slot by a means other than an exit - a
//! release, a cancel, a retry, a freed log name, a deadline - and each case
//! asserts it starts within [`WINDOW`] of that, with the long visit still
//! running. A case that misses the window releases the long visit and reports
//! when ticket 2 did start, so a failure says whether the start waited for the
//! exit. No model runs: the agent is a Python stand-in.
//! §FS-rhei-inflight-refill §FS-rhei-run.5

use std::fs;
use std::io::{Read as _, Write as _};
use std::thread;
use std::time::{Duration, Instant};

use super::provider_limit_support::*;
use super::*;

/// How long after its trigger a ticket may take to start in the free slot:
/// many 1 s slices and a strict reload, with room for a loaded runner. Wide is
/// safe: the long visit cannot exit while `hold-slow` exists, so a start inside
/// the window is a slice's start and never an exit's.
const WINDOW: Duration = Duration::from_secs(15);

/// How long the negative case watches a stalled ticket for a second spawn.
const QUIET: Duration = Duration::from_secs(5);

/// The stand-in agent. Every start appends `<ticket> <state>` to `starts.log`
/// and every end to `ends.log`, beside the script rather than in the plan root,
/// so the fixture's own writes are no change the run could see. `slow` stays in
/// its visit while `hold-slow` exists (120 s at most). `other` writes no result,
/// so its visit stalls, until `finish` exists. Everything else writes a result.
const AGENT: &str = r#"here = pathlib.Path(__file__).resolve().parent
local = env('RHEI_TASK_ID_LOCAL')
state = env('RHEI_STATE')
append(here / 'starts.log', local + ' ' + state + '\n')
if state == 'slow':
    until = time.monotonic() + 120
    while (here / 'hold-slow').exists() and time.monotonic() < until:
        time.sleep(.05)
if state == 'other' and not (here / 'finish').exists():
    print('did nothing')
else:
    result('## Result\n\n' + local + ' finished ' + state + '.\n')
append(here / 'ends.log', local + ' ' + state + '\n')
"#;

/// Every state concurrent, so no case is serialized by §FS-rhei-run.5.2.
const MACHINE: &str = r#"name: inflight-refill
version: 1
states:
  slow:
    initial: true
    target: mock:mock:slow
    concurrent: true
  blocked:
    gating: true
    description: A person releases it
  win:
    target: mock:mock:win
    concurrent: true
  other:
    target: mock:mock:other
    concurrent: true
    attempts: 1
  waiting:
    target: mock:mock:poll
    concurrent: true
    poll:
      interval: 3s
      max_attempts: 2
  supervising:
    target: mock:mock:sup
    concurrent: true
    execute_on: child-terminal
    visits: 6
  parked:
    gating: true
    description: Waiting on something outside
  completed:
    final: true
  cancelled:
    final: true
transitions:
  - { from: slow, to: completed }
  - { from: blocked, to: win }
  - { from: win, to: completed }
  - { from: other, to: completed }
  - { from: waiting, to: waiting, condition: pollAttempts < pollMaxAttempts }
  - { from: waiting, to: completed, condition: pollAttempts >= pollMaxAttempts }
  - { from: supervising, to: completed, condition: openDescendants < 1 }
  - { from: supervising, to: supervising }
  - { from: parked, to: completed }
  - { from: "*", to: cancelled }
"#;

const LONG: (&str, &str) = ("01.md", "### Task 1: Long\n**State:** slow\n");

/// A workspace of the long ticket and `second`, with the long visit held.
fn fixture(name: &str, second: &str, machine: &str) -> ProviderFixture {
    let fixture = ProviderFixture::new(name, &[LONG, ("02.md", second)], machine, AGENT);
    fs::write(fixture.dir.join("hold-slow"), "").unwrap();
    fixture
}

/// `rhei run --parallel 2` on the fixture, with `extra` after it.
fn start(fixture: &ProviderFixture, extra: &[&str]) -> RunningChild {
    let mut command = rhei_command(fixture.root.join(".home"));
    command.arg("--state-machine").arg(&fixture.machine).arg("run").arg(&fixture.root);
    command.args(["--no-tui", "--parallel", "2"]).args(extra);
    RunningChild::spawn(&mut command, &fixture.dir, "run")
}

/// How many `<ticket> <state>` lines the agent wrote to `log`.
fn count(fixture: &ProviderFixture, log: &str, line: &str) -> usize {
    let text = fs::read_to_string(fixture.dir.join(log)).unwrap_or_default();
    text.lines().filter(|seen| *seen == line).count()
}

/// Start the run and wait until the long visit is in flight.
fn start_beside_long_visit(fixture: &ProviderFixture, extra: &[&str]) -> RunningChild {
    let mut run = start(fixture, extra);
    wait_for("the long visit to start", &mut run, || count(fixture, "starts.log", "1 slow") == 1);
    run
}

/// `rhei <args>` from another shell, as an operator would while the run is live.
fn operator(fixture: &ProviderFixture, args: &[&str]) {
    let out = rhei_command(fixture.root.join(".home"))
        .arg("--state-machine")
        .arg(&fixture.machine)
        .args(args)
        .output()
        .expect("run the operator's rhei command");
    assert!(
        out.status.success(),
        "fixture: rhei {args:?} while the run is live: {}{}",
        stdout(&out),
        stderr(&out)
    );
}

/// Assert that `started` holds within [`WINDOW`] of `trigger` while the long
/// visit is still in flight. On a miss, release the long visit and say how long
/// after the trigger the ticket did start, so the failure shows whether its
/// start waited for the long worker's exit. §FS-rhei-inflight-refill
fn assert_starts_beside_long_visit(
    fixture: &ProviderFixture,
    run: &mut RunningChild,
    trigger: Instant,
    what: &str,
    started: impl Fn() -> bool,
) {
    loop {
        if started() {
            assert_eq!(
                count(fixture, "ends.log", "1 slow"),
                0,
                "fixture: the long visit ended before {what} started"
            );
            let _ = fs::remove_file(fixture.dir.join("hold-slow"));
            return;
        }
        if let Some(status) = run.child().try_wait().expect("inspect run status") {
            panic!("the run exited {status} before {what} started; {}", run.output());
        }
        if trigger.elapsed() >= WINDOW {
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    let missed = trigger.elapsed();
    let released = Instant::now();
    fs::remove_file(fixture.dir.join("hold-slow")).unwrap();
    wait_for(&format!("{what} to start once the long visit is released"), run, &started);
    panic!(
        "{what} did not start within {missed:.1?} of becoming ready while the long visit was in \
         flight and a slot was free; it started only once the long visit was released and \
         exited, {:.1?} after that release; {}",
        released.elapsed(),
        run.output()
    );
}

/// A gate released by `rhei transition` from another shell starts in the free
/// slot while the long visit runs. §FS-rhei-inflight-refill.3
#[test]
fn an_outside_transition_starts_in_the_free_slot_while_a_worker_runs() {
    let fixture =
        fixture("inflight-outside-transition", "### Task 2: Gated\n**State:** blocked\n", MACHINE);
    let mut run = start_beside_long_visit(&fixture, &["--no-dashboard"]);
    let root = fixture.root.to_str().unwrap();
    let trigger = Instant::now();
    operator(&fixture, &["transition", root, "--task", "2", "--from", "blocked", "--to", "win"]);
    assert_starts_beside_long_visit(&fixture, &mut run, trigger, "the released ticket", || {
        count(&fixture, "starts.log", "2 win") == 1
    });
}

/// `url` of the live run's loopback server, once `runtime/dashboard.json` names it.
fn dashboard_url(fixture: &ProviderFixture, run: &mut RunningChild) -> String {
    let path = fixture.root.join("runtime/dashboard.json");
    let mut url = String::new();
    wait_for("the run to publish its dashboard", run, || {
        let raw = fs::read_to_string(&path).unwrap_or_default();
        let parsed: Option<serde_json::Value> = serde_json::from_str(&raw).ok();
        url = parsed
            .and_then(|value| value.get("url").and_then(|url| url.as_str().map(str::to_string)))
            .unwrap_or_default();
        !url.is_empty()
    });
    url
}

/// POST `body` to `route` on the run's loopback server and return its JSON reply.
fn post(url: &str, route: &str, body: &str) -> serde_json::Value {
    let addr = url.strip_prefix("http://").unwrap_or(url).trim_end_matches('/');
    let mut stream = std::net::TcpStream::connect(addr).expect("connect to the run's dashboard");
    stream.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
    let request = format!(
        "POST {route} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).expect("send the release");
    let mut response = Vec::new();
    stream.read_to_end(&mut response).expect("read the reply");
    let split =
        response.windows(4).position(|window| window == b"\r\n\r\n").expect("an HTTP reply");
    serde_json::from_slice(&response[split + 4..]).expect("a JSON reply")
}

/// A gate released through the run's own dashboard starts in the free slot
/// while the long visit runs, not "on its next pass". §FS-rhei-viz.5.1.3
/// §FS-rhei-inflight-refill.3
#[test]
fn a_dashboard_gate_release_starts_in_the_free_slot_while_a_worker_runs() {
    let fixture =
        fixture("inflight-dashboard-release", "### Task 2: Gated\n**State:** blocked\n", MACHINE);
    let mut run = start_beside_long_visit(&fixture, &["--dashboard"]);
    let url = dashboard_url(&fixture, &mut run);
    let trigger = Instant::now();
    let body = r#"{"task_id":"workspace.2","from":"blocked","to":"win"}"#;
    let reply = post(&url, "/transition-gate", body);
    assert_eq!(reply["ok"], true, "fixture: the run accepted the release: {reply}");
    assert_starts_beside_long_visit(&fixture, &mut run, trigger, "the released ticket", || {
        count(&fixture, "starts.log", "2 win") == 1
    });
}

/// A child cancelled from another shell leaves its `execute_on: child-terminal`
/// supervisor owing a visit, and that visit starts in the free slot while the
/// long visit runs. §FS-rhei-inflight-refill.5.1
#[test]
fn a_cancelled_child_wakes_its_supervisor_in_the_free_slot_while_a_worker_runs() {
    let parent =
        "### Task 2: Parent\n**State:** supervising\n\n#### Task 2.1: Child\n**State:** parked\n";
    let fixture = fixture("inflight-cancelled-child", parent, MACHINE);
    let mut run = start_beside_long_visit(&fixture, &["--no-dashboard"]);
    // The child moves only once the run has applied the first visit's self-loop,
    // so the cancel is the change that leaves a visit owed.
    let ledger = fixture.root.join("runtime/state-transitions.log");
    wait_for("the supervisor's first visit to be applied", &mut run, || {
        let text = fs::read_to_string(&ledger).unwrap_or_default();
        text.lines().any(|line| line == "workspace.2 supervising@supervising")
    });
    assert_eq!(count(&fixture, "starts.log", "2 supervising"), 1, "fixture: one visit so far");
    let root = fixture.root.to_str().unwrap();
    let trigger = Instant::now();
    operator(
        &fixture,
        &[
            "transition",
            root,
            "--task",
            "2.1",
            "--from",
            "parked",
            "--to",
            "cancelled",
            "--result",
            "Dropped.",
        ],
    );
    assert_starts_beside_long_visit(
        &fixture,
        &mut run,
        trigger,
        "the supervisor's owed visit",
        || count(&fixture, "starts.log", "2 supervising") == 2,
    );
}

/// A ticket whose visit spent its one attempt, re-armed by `rhei retry` from
/// another shell, starts again in the free slot while the long visit runs.
/// §FS-rhei-run.3.6.1 §FS-rhei-inflight-refill.5.2
#[test]
fn a_retry_from_another_shell_starts_in_the_free_slot_while_a_worker_runs() {
    let fixture = fixture("inflight-retry", "### Task 2: Spent\n**State:** other\n", MACHINE);
    let mut run = start_beside_long_visit(&fixture, &["--no-dashboard"]);
    wait_for("the run to halt the spent attempt", &mut run, || {
        run_text(&fixture).contains("halting Task workspace.2 in state 'other': 1 attempts spent")
    });
    // The halt line is printed at the exit; the refill after it then keeps the stall as
    // halted, and prints nothing. A retry inside that gap reads as an ordinary stall and
    // waits for an exit, so the operator retries a slice or two after the line, as a person would.
    thread::sleep(Duration::from_secs(2));
    assert_eq!(count(&fixture, "starts.log", "2 other"), 1, "fixture: one attempt so far");
    fs::write(fixture.dir.join("finish"), "").unwrap();
    let root = fixture.root.to_str().unwrap();
    let trigger = Instant::now();
    operator(&fixture, &["retry", root, "--task", "2"]);
    assert_starts_beside_long_visit(&fixture, &mut run, trigger, "the retried ticket", || {
        count(&fixture, "starts.log", "2 other") == 2
    });
}

/// agent-grounds/rhei#779: a spawn refused because its log name is taken starts
/// in the free slot once the file is moved away, while the long visit runs.
/// §FS-rhei-run.3.6.1 §FS-rhei-inflight-refill.5.2
#[test]
fn a_refused_log_name_moved_away_starts_in_the_free_slot_while_a_worker_runs() {
    let fixture = fixture("inflight-refused-log", "### Task 2: Refused\n**State:** win\n", MACHINE);
    let logs = fixture.root.join("runtime/logs");
    fs::create_dir_all(&logs).unwrap();
    let stray = logs.join("task-workspace.2-win-mock-mock-win.log");
    fs::write(&stray, "left by a killed run\n").unwrap();
    let mut run = start_beside_long_visit(&fixture, &["--no-dashboard"]);
    wait_for("the refusal of ticket 2's log name", &mut run, || {
        run_text(&fixture).contains("exists and no spawn record accounts for it")
    });
    assert_eq!(count(&fixture, "starts.log", "2 win"), 0, "fixture: the refused ticket waits");
    let trigger = Instant::now();
    fs::rename(&stray, fixture.dir.join("moved-away.log")).unwrap();
    assert_starts_beside_long_visit(&fixture, &mut run, trigger, "the freed ticket", || {
        count(&fixture, "starts.log", "2 win") == 1
    });
}

/// A poll whose next attempt falls due while the long visit runs starts within
/// a slice of its deadline. §FS-rhei-run.5.1 §FS-rhei-inflight-refill.3
#[test]
fn a_poll_deadline_falling_due_starts_in_the_free_slot_while_a_worker_runs() {
    let fixture =
        fixture("inflight-poll-deadline", "### Task 2: Poll\n**State:** waiting\n", MACHINE);
    let mut run = start_beside_long_visit(&fixture, &["--no-dashboard"]);
    wait_for("the first poll attempt to end", &mut run, || {
        count(&fixture, "ends.log", "2 waiting") == 1
    });
    // The deadline is `poll.interval` after that attempt ended.
    let trigger = Instant::now() + Duration::from_secs(3);
    assert_starts_beside_long_visit(&fixture, &mut run, trigger, "the next poll attempt", || {
        count(&fixture, "starts.log", "2 waiting") == 2
    });
}

/// The negative: a ticket whose worker ended without moving it is not spawned
/// again while the long visit runs and nothing else moves, however many slices
/// pass. A slice is not progress. §FS-rhei-inflight-refill.5 §FS-rhei-run.3.6
#[test]
fn a_stalled_ticket_is_not_respawned_while_a_worker_runs_and_nothing_moves() {
    let machine = MACHINE.replace("    attempts: 1\n", "    attempts: 3\n");
    let fixture = fixture("inflight-no-churn", "### Task 2: Stalls\n**State:** other\n", &machine);
    let mut run = start_beside_long_visit(&fixture, &["--no-dashboard"]);
    wait_for("the stalled attempt to end", &mut run, || {
        count(&fixture, "ends.log", "2 other") == 1
    });
    thread::sleep(QUIET);
    let starts = count(&fixture, "starts.log", "2 other");
    assert_eq!(count(&fixture, "ends.log", "1 slow"), 0, "fixture: the long visit still runs");
    let _ = fs::remove_file(fixture.dir.join("hold-slow"));
    assert_eq!(
        starts,
        1,
        "the stalled ticket was spawned {starts} times in {QUIET:?} while the long visit ran \
         and nothing moved; once expected; {}",
        run.output()
    );
}

/// Everything the run printed so far.
fn run_text(fixture: &ProviderFixture) -> String {
    format!(
        "{}\n{}",
        stdout_from_file(fixture.dir.join("run.stdout")),
        stderr_from_file(fixture.dir.join("run.stderr"))
    )
}
