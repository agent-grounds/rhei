//! What `rhei runs` says about a live run that has nothing to do until a poll
//! comes due or a person moves a gate (#777).
//!
//! The ticket's reproducer, made portable: one ticket in a poll state shaped
//! like a release hold, whose checker exits 75 ("not yet") every time. After
//! its first attempt the run sleeps for thirty minutes, and `rhei runs`, its
//! `--json` array, `runtime/run.json` and the registry entry must all say it
//! is waiting — on what, and until when — while `status` stays `running`.
// §FS-rhei-run-headless.2.1 §FS-rhei-run-headless.2.2 §FS-rhei-run-headless.6.3
// §FS-rhei-states.2.5 §FS-rhei-run.5.1

#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::time::{Duration, Instant};

#[cfg(unix)]
use super::headless_support::{wait_until, Workspace};
#[cfg(unix)]
use super::provider_limit_support::utc_at;
#[cfg(unix)]
use super::{fixture_command, stdout, write_python_agent};

/// The issue's machine: a release hold that self-loops on 75 for up to two
/// weeks of half-hour attempts, beside a human gate for the mixed case.
#[cfg(unix)]
fn hold_machine(check: &str) -> String {
    format!(
        r#"name: release-hold
version: 1
states:
  holding:
    initial: true
    description: Wait for the release tag
    program:
      command: {check}
    program_timeout: 2m
    poll:
      interval: 30m
      max_attempts: 672
      waiting_on: a release tag
  approval:
    description: Waiting on a human decision
    gating: true
  done:
    final: true
    description: Released
transitions:
  - from: holding
    to: holding
    exit_code: 75
  - from: holding
    to: done
    exit_code: 0
  - from: approval
    to: done
"#
    )
}

/// A workspace running `plan` under the release-hold machine, its checker the
/// issue's `./check.sh`: exit 75 on every attempt.
#[cfg(unix)]
fn hold_workspace(prefix: &str, plan: &str) -> Workspace {
    let ws = Workspace::new(prefix, 0);
    let check = write_python_agent(&ws.root, "check.py", "sys.exit(75)\n");
    fs::write(ws.machine(), hold_machine(&fixture_command(&check))).expect("machine");
    fs::write(ws.plan(), plan).expect("plan");
    ws
}

/// Launch detached and wait, on the log's own words, for the sleep the ticket
/// reported: the first attempt has exited 75 and the run has nothing to do.
#[cfg(unix)]
fn launch_until_asleep(ws: &Workspace) -> String {
    let id = ws.launch_headless();
    let log = ws.root.join("runtime/run.log");
    // A detached run with a gate open parks on the gate instead of sleeping
    // (§FS-rhei-run-headless.1.2); either way it has nothing to do.
    let asleep = || {
        fs::read_to_string(&log).is_ok_and(|t| {
            t.contains("No ready tasks; sleeping") || t.contains("Waiting for human gate decisions")
        })
    };
    let deadline = Instant::now() + Duration::from_secs(60);
    while !asleep() {
        let text = fs::read_to_string(&log).unwrap_or_default();
        assert!(Instant::now() < deadline, "the run never slept on its poll; run.log:\n{text}");
        std::thread::sleep(Duration::from_millis(100));
    }
    id
}

/// The deadline rhei itself persisted for `holding`, as the RFC 3339 instant
/// every surface must name. §FS-rhei-run-headless.2.2
#[cfg(unix)]
fn persisted_next_attempt(ws: &Workspace) -> String {
    let text = ws.plan_text();
    // The frontmatter rhei writes follows the title line, between two `---`.
    let front = text
        .split_once("\n---\n")
        .and_then(|(_, rest)| rest.split_once("\n---\n").map(|(front, _)| front))
        .unwrap_or_else(|| panic!("the sleeping run persisted no frontmatter:\n{text}"));
    let yaml: serde_yaml::Value = serde_yaml::from_str(front).expect("frontmatter is YAML");
    let tasks = yaml["metadata"]["tasks"].as_mapping().expect("metadata.tasks");
    let epoch = tasks
        .values()
        .find_map(|task| task["pollNextAttemptAt"]["holding"].as_u64())
        .unwrap_or_else(|| panic!("no pollNextAttemptAt.holding in:\n{front}"));
    utc_at(epoch)
}

#[cfg(unix)]
fn registry_entry(ws: &Workspace, id: &str) -> serde_json::Value {
    let path = ws.home.join("state/rhei/runs").join(format!("{id}.json"));
    let raw = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&raw).expect("registry entry is JSON")
}

#[cfg(unix)]
fn listed_json(ws: &Workspace, id: &str) -> serde_json::Value {
    let out = ws.rhei(&["runs", "--json"]);
    assert!(out.status.success(), "rhei runs --json failed");
    let runs: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("a JSON array");
    runs.as_array()
        .and_then(|runs| runs.iter().find(|run| run["id"] == id))
        .cloned()
        .unwrap_or_else(|| panic!("run {id} is not listed in:\n{}", stdout(&out)))
}

/// The run's own line in the text listing: the one that starts with its id.
#[cfg(unix)]
fn status_column(listing: &str, id: &str) -> String {
    let line = listing
        .lines()
        .find(|line| line.trim_start().starts_with(id))
        .unwrap_or_else(|| panic!("run {id} has no line in:\n{listing}"));
    line.split_whitespace().nth(1).unwrap_or_default().to_string()
}

/// Every copy of the descriptor gives one answer, and `status` is untouched.
#[cfg(unix)]
fn assert_activity(
    ws: &Workspace,
    id: &str,
    phase: &str,
    waits: &serde_json::Value,
) -> serde_json::Value {
    let copies = [
        ("rhei runs --json", listed_json(ws, id)),
        ("runtime/run.json", ws.descriptor().expect("runtime/run.json")),
        ("the registry entry", registry_entry(ws, id)),
    ];
    for (name, descriptor) in &copies {
        assert_eq!(descriptor["status"], "running", "{name} keeps the lifecycle status");
        assert_eq!(descriptor["phase"], phase, "{name} carries the run's phase:\n{descriptor:#}");
        assert_eq!(&descriptor["waits"], waits, "{name} carries the wait rows:\n{descriptor:#}");
        let observed = descriptor["activity_observed_at"].as_str().unwrap_or_else(|| {
            panic!("{name} carries no activity_observed_at instant:\n{descriptor:#}")
        });
        let started = descriptor["started_at"].as_str().expect("started_at");
        assert!(observed.ends_with('Z') && observed >= started, "{name}: {observed} < {started}");
    }
    copies[0].1.clone()
}

/// The ticket's own case: every open ticket is the sleeping poll.
// §FS-rhei-run-headless.6.3 §FS-rhei-run-headless.2.2 §FS-rhei-states.2.5
#[cfg(unix)]
#[test]
#[ignore = "red until #777: rhei runs lists a run parked on its poll as plain running, \
            with no phase, waits or next attempt; implement removes this"]
fn a_run_sleeping_on_its_only_poll_is_listed_as_waiting_with_label_and_next_attempt() {
    let ws = hold_workspace(
        "runs-waiting-poll",
        "# Rhei: Release hold\n\n## Tasks\n\n### Task 1: Ship once tagged\n**State:** holding\n",
    );
    let id = launch_until_asleep(&ws);
    let next = persisted_next_attempt(&ws);

    let listing = stdout(&ws.rhei(&["runs"]));
    assert_eq!(status_column(&listing, &id), "waiting", "the status column:\n{listing}");
    let row = format!("plan.1 holding: waiting on a release tag; next attempt {next}");
    assert!(listing.lines().any(|l| l.trim() == row), "no `{row}` line in:\n{listing}");
    let earliest = format!("next attempt {next}");
    assert!(listing.lines().any(|l| l.trim() == earliest), "no `{earliest}` in:\n{listing}");

    let waits = serde_json::json!([{
        "task_id": "plan.1",
        "state": "holding",
        "kind": "poll",
        "waiting_on": "a release tag",
        "next_attempt_at": next,
    }]);
    assert_activity(&ws, &id, "waiting", &waits);
}

/// A gate beside the poll is still a wait: it has a row of its own and no
/// invented retry time, and the run's next attempt is the poll's.
// §FS-rhei-run-headless.2.2 §FS-rhei-run-headless.6.3
#[cfg(unix)]
#[test]
#[ignore = "red until #777: a run parked on a gate and a poll carries no gate wait row; \
            implement removes this"]
fn a_run_parked_on_a_gate_and_a_poll_lists_both_and_promises_no_gate_retry() {
    let ws = hold_workspace(
        "runs-waiting-mixed",
        "# Rhei: Release hold\n\n## Tasks\n\n### Task 1: Ship once tagged\n**State:** holding\n\n\
         ### Task 2: Approve the release\n**State:** approval\n",
    );
    let id = launch_until_asleep(&ws);
    let next = persisted_next_attempt(&ws);

    let listing = stdout(&ws.rhei(&["runs"]));
    assert_eq!(status_column(&listing, &id), "waiting", "the status column:\n{listing}");
    let gate = "plan.2 approval: gate; no timed retry";
    assert!(listing.lines().any(|l| l.trim() == gate), "no `{gate}` line in:\n{listing}");
    let earliest = format!("next attempt {next}");
    assert!(listing.lines().any(|l| l.trim() == earliest), "no `{earliest}` in:\n{listing}");

    let waits = serde_json::json!([
        {"task_id": "plan.1", "state": "holding", "kind": "poll",
         "waiting_on": "a release tag", "next_attempt_at": next},
        {"task_id": "plan.2", "state": "approval", "kind": "gate",
         "waiting_on": null, "next_attempt_at": null},
    ]);
    assert_activity(&ws, &id, "waiting", &waits);
}

/// The other side of the line: a run with a ticket executing is active, and
/// the listing keeps calling it `running`.
// §FS-rhei-run-headless.2.1 §FS-rhei-run-headless.6.3
#[cfg(unix)]
#[test]
#[ignore = "red until #777: a working run's descriptor carries no `phase: active`; \
            implement removes this"]
fn a_run_with_a_ticket_executing_is_active_and_listed_as_running() {
    let ws = Workspace::new("runs-active", 0);
    let marker = ws.root.join("started");
    let work = write_python_agent(
        &ws.root,
        "slow.py",
        &format!("open(r\"{}\", \"w\").write(\"x\")\ntime.sleep(60)\n", marker.display()),
    );
    fs::write(ws.machine(), super::headless_support::program_machine(&work)).expect("machine");
    let id = ws.launch_headless();
    wait_until("the first ticket's program to start", Duration::from_secs(60), || marker.is_file());

    let listing = stdout(&ws.rhei(&["runs"]));
    assert_eq!(status_column(&listing, &id), "running", "the status column:\n{listing}");
    assert_activity(&ws, &id, "active", &serde_json::json!([]));
}
