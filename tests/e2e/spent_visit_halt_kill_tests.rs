//! Issue #789: a poll visit halted by its kills is the other halt naming
//! `rhei retry`, so it writes a `spent_visit_halt` with `reason_code`
//! `kills_spent` and its row carries the mark. Unix-only, as the fixture is.
// §FS-rhei-run-json.2.1 §FS-rhei-agents.3.2.3 §FS-rhei-list.4.2 §FS-rhei-retry.2

use super::killed_run_support::*;
use super::spent_visit_halt_support::*;
use super::*;
use serde_json::json;

/// The fixture of `a_poll_visit_killed_twice_halts_naming_rhei_retry`: two runs
/// killed mid-attempt, then a third whose spawn site halts the visit.
#[test]
#[ignore = "red until #789: a poll visit halted by its kills writes no spent_visit_halt kills_spent; implement removes this"]
fn a_poll_visit_halted_by_its_kills_records_kills_spent_and_is_marked() {
    let fx = Fixture::poll("rhei-789-killed-poll");
    fx.hold("waiting");
    for (n, name) in [(1, "first"), (2, "second")] {
        let mut run = fx.spawn_run(name);
        let pgid = fx.wait_for_hold("waiting", n, &mut run, name);
        fx.kill_run_and_settle(run, pgid, name);
    }
    let (status, output) = fx.run_to_end("third");
    assert!(!status.success(), "the second kill halts the poll visit\n{output}");
    let records = event_log(&fx.workspace);
    let halts = halt_lines(&records, "workspace.1");
    assert_eq!(halts.len(), 1, "one halt line:\n{}", digest(&records));
    let line = halts[0]["text"].as_str().unwrap();
    assert!(line.contains("killed together with its run 2 times on this visit"), "{line}");
    let found = spent_records(&records, "workspace.1");
    assert_eq!(found.len(), 1, "exactly one `{RECORD}`:\n{}", digest(&records));
    let expected = json!({
        "task": "workspace.1",
        "state": "waiting",
        "reason_code": "kills_spent",
        "hold": "unmet",
        "spent": 2,
        "allowance": 1,
        "owed": [],
        "remedy": "rhei retry workspace.1",
        "identity": null,
    });
    assert_eq!(payload(found[0]), expected, "the kill halt's record");

    let mut list = rhei_command(fx.dir.join(".home"));
    list.arg("--state-machine").arg(&fx.machine).arg("list").arg(&fx.workspace).arg("--json");
    let listed = CliRun::from(&list.output().expect("rhei list"));
    assert_success(&listed);
    assert_eq!(row(&rows(&listed.stdout), "workspace.1")[MARK], "rhei retry workspace.1");
}
