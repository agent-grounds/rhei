//! Issue #789, author's note 3: a poll whose reverted attempts have spent
//! `poll.max_attempts` is halted at its spawn site, but `rhei retry` refuses
//! it, so it gets neither a `spent_visit_halt` nor the `spent_visit` mark.
// §FS-rhei-run-json.2.1 §FS-rhei-list.4.2 §FS-rhei-run.3.7.4 §FS-rhei-retry.2

use super::python_fixture::fixture_command_with_args;
use super::spent_visit_halt_support::*;
use super::worker_edit_revert_race_tests::{poll_machine, workspace, POLL_CULPRIT};
use super::*;

/// Guard: it passes today because nothing writes the record yet, and must
/// still pass once something does. The bound is spent by lowering
/// `poll.max_attempts` under a deadline still ahead, as in
/// `a_lowered_poll_bound_halts_its_ticket_instead_of_waiting_for_its_deadline`.
#[test]
fn a_poll_spent_by_reverted_attempts_gets_no_record_and_no_mark() {
    let dir = unique_temp_dir("rhei-789-reverted-poll");
    let script = write_python_agent(&dir, "poll.py", POLL_CULPRIT);
    let machine = poll_machine(&fixture_command_with_args(&script, &[]))
        .replace("interval: 3s", "interval: 20s");
    let task = "### Task 1: One\n**State:** waiting\n\nBody.\n";
    let (ws, machine) = workspace(&dir, &[("01-t.md", task)], &machine);
    let args = ["--no-tui", "--no-callbacks", "--until-idle"];
    run_cli("run", &ws, &machine, &args);
    let lowered = fs::read_to_string(&machine).expect("read the machine");
    fs::write(&machine, lowered.replace("max_attempts: 3", "max_attempts: 1")).unwrap();

    let halted = run_cli("run", &ws, &machine, &args);
    assert_eq!(halted.status.code(), Some(1), "{}{}", halted.stdout, halted.stderr);
    let records = event_log(&ws);
    let halts = halt_lines(&records, "ws.1");
    assert_eq!(halts.len(), 1, "the spawn site halts the spent poll:\n{}", digest(&records));
    let line = halts[0]["text"].as_str().unwrap();
    assert!(line.contains("1 attempts spent") && !line.contains("rhei retry"), "{line}");
    assert!(spent_records(&records, "ws.1").is_empty(), "no record:\n{}", digest(&records));
    let listed = run_cli("list", &ws, &machine, &["--json"]);
    assert_success(&listed);
    assert!(!any_marked(&rows(&listed.stdout)), "no mark: {}", listed.stdout);
}
