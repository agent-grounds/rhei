//! What a supervising visit moves by `rhei transition` stands; what it moves or
//! claims by hand on a held step is put back (agent-grounds/rhei#791).
//!
//! The recorded-move cases are live today and guard against a check that puts
//! back too much; the hand-edit cases are red until the check exists.
//! §FS-rhei-supervisor-rewrite.6

use super::supervisor_rewrite_support::*;
use super::worker_edit_revert_support::portable;
use super::*;

/// A cancel of `1.4` recorded with `rhei transition --supervisor … --result`,
/// beside a rewrite of `1.2`, leaves `1.4` cancelled with its result link and
/// puts nothing back: a recorded move is not an edit.
// §FS-rhei-supervisor-rewrite.6 §FS-rhei-supervision.6
#[test]
fn a_recorded_cancel_beside_a_rewrite_stands() {
    let chain = Chain::new(
        "cancel",
        Machine::Example,
        r#"if visit == 2 and attempt == 1:
    rewrite('1.2', 'Make the lexer reject an unterminated string',
            'Return a diagnostic instead of panicking. The parser needs no change.')
    cancel('1.4', 'fix')"#,
    );
    let ran = chain.run(&[]);

    let dropped = chain.section("1.4");
    assert!(dropped.contains("\n**State:** cancelled\n"), "the cancel stands:\n{dropped}");
    assert!(dropped.contains("> **Result:**"), "with its result link:\n{dropped}");
    let fix = chain.section("1.2");
    assert!(fix.starts_with(&format!("#### Task 1.2: {LEXER_TITLE}\n")), "got:\n{fix}");
    assert!(!ran.combined().contains("may not change"), "nothing put back\n{}", ran.output());
    assert!(chain.supervisor_reverts().is_empty(), "nothing charged\n{}", chain.journal());
    assert!(!chain.spawns().iter().any(|l| l.contains("attempt=2")), "{:#?}", chain.spawns());
    assert_success(&ran.run);
    assert_task_state(&chain.ws, &chain.machine, "1", "completed");
}

/// Note 2: a cancel recorded during the visit stands on a step with history
/// too. In a machine that declares the brief, `1.2` briefed at visit 1 is not
/// untouched at visit 2; cancelling it there keeps its State and result link,
/// and nothing is put back. Live today, as a guard.
// §FS-rhei-supervisor-rewrite.6 §FS-rhei-supervisor-rewrite.3
#[test]
fn a_recorded_cancel_stands_on_a_step_with_history() {
    let chain = Chain::new(
        "cancel-history",
        Machine::BriefDeclared,
        r#"if visit == 1:
    brief('1.2', 'Fix what the review finds.\n')
if visit == 2 and attempt == 1:
    cancel('1.2', 'fix')
    cancel('1.3', 'review')
    cancel('1.4', 'fix')"#,
    );
    let ran = chain.run(&[]);

    let briefed = chain.section("1.2");
    assert!(briefed.contains("\n**State:** cancelled\n"), "the cancel stands:\n{briefed}");
    assert!(briefed.contains("> **Result:**"), "with its result link:\n{briefed}");
    assert!(!ran.combined().contains("may not change"), "nothing put back\n{}", ran.output());
    assert!(chain.supervisor_reverts().is_empty(), "nothing charged\n{}", chain.journal());
    assert_success(&ran.run);
    assert_task_state(&chain.ws, &chain.machine, "1", "completed");
}

/// A `**State:**` line moved by hand, with no transition, is put back; so is a
/// deleted step, which returns in its place.
// §FS-rhei-supervisor-rewrite.2 §FS-rhei-supervisor-rewrite.6 §FS-rhei-supervisor-rewrite.8
#[test]
#[ignore = "red until #791: a hand-moved State line and a deleted step are put back; implement removes this"]
fn a_hand_moved_state_and_a_deleted_step_are_put_back() {
    let moved = Chain::new(
        "hand-state",
        Machine::Example,
        r#"if visit == 2 and attempt == 1:
    replace_in('1.4', '**State:** fix\n', '**State:** cancelled\n')"#,
    );
    let ran = moved.run(&[]);
    for expected in ["Task ss.1.4's **State:** line.", "attempt 1 of 2 spent"] {
        assert!(ran.combined().contains(expected), "`{expected}`\n{}", ran.output());
    }
    let step = moved.section("1.4");
    assert!(step.contains("\n**State:** completed\n"), "put back to fix, and it ran:\n{step}");
    assert_success(&ran.run);

    let deleted = Chain::new(
        "deleted",
        Machine::Example,
        r#"if visit == 2 and attempt == 1:
    delete('1.4')"#,
    );
    let ran = deleted.run(&[]);
    assert!(
        ran.combined().contains("Task ss.1.4, which was deleted or renumbered."),
        "{}",
        ran.output()
    );
    let file = deleted.file();
    let step = Chain::section_in(&file, "1.4").unwrap_or_else(|| panic!("1.4 is back:\n{file}"));
    assert!(step.starts_with("#### Task 1.4: Fix remaining\n"), "in its own words:\n{step}");
    assert!(step.contains("\n**Prior:** Task 1.3\n"), "got:\n{step}");
    assert!(
        file.find("#### Task 1.3:") < file.find("#### Task 1.4:"),
        "1.4 returns after 1.3, where it stood:\n{file}"
    );
    assert_success(&ran.run);
    assert_task_state(&deleted.ws, &deleted.machine, "1", "completed");
}

/// Note 1: a hand-added `**Assignee:**` on an untouched step is put back. Kept,
/// it would make `1.3` in flight, so nothing would dispatch it after the
/// release and the supervisor would never be ready again.
// §FS-rhei-supervisor-rewrite.2 §FS-rhei-supervision.3.2
#[test]
#[ignore = "red until #791: a hand-added Assignee on an untouched step is put back; implement removes this"]
fn a_hand_added_assignee_on_an_untouched_step_is_put_back() {
    let chain = Chain::new(
        "assignee",
        Machine::Example,
        r#"if visit == 2 and attempt == 1:
    replace_in('1.3', '**Prior:** Task 1.2\n', '**Prior:** Task 1.2\n**Assignee:** someone\n')"#,
    );
    let ran = chain.run(&[]);

    let review = chain.section("1.3");
    assert!(!review.contains("**Assignee:**"), "the claim is put back:\n{review}");
    for expected in ["Task ss.1.3's **Assignee:** line.", "attempt 1 of 2 spent"] {
        assert!(ran.combined().contains(expected), "`{expected}`\n{}", ran.output());
    }
    assert_success(&ran.run);
    assert_task_state(&chain.ws, &chain.machine, "1", "completed");
}

/// Note 3: `rhei reset --task` run during the visit deletes `1.1`'s ledger row
/// and moves it back with no new row. The ledger no longer starts with its
/// spawn text, so the run puts back no State line, does not charge the
/// supervisor for the operator's reset, and says why.
///
/// `1.1` is finished before the run starts, so the reset reopens a step that
/// has not been spawned in this run.
// §FS-rhei-supervisor-rewrite.6.1 §FS-rhei-supervisor-rewrite.10 §FS-rhei-reset.2.5
#[test]
#[ignore = "red until #791: a ledger rewritten during the visit puts back no State line and says why; implement removes this"]
fn a_reset_during_the_visit_is_not_put_back_and_the_warning_says_why() {
    let chain = Chain::new(
        "reset",
        Machine::Example,
        r#"if visit == 1 and attempt == 1:
    rhei('reset', str(root), '--task', 'ss.1.1', '--yes')"#,
    );
    std::fs::create_dir_all(chain.ws.join("runtime/review")).expect("create the review dir");
    std::fs::write(chain.ws.join("runtime/review/ss.1.1.md"), "findings\n").expect("findings");
    assert_success(&chain.cli("complete", &["--task", "1.1", "--result", "reviewed"]));

    let ran = chain.run(&[]);
    let out = ran.combined();
    for expected in [
        "warning: Task ss.1's visit: the transition ledger no longer starts with what it held when this attempt spawned,",
        "so no **State:**, result or **Assignee:** line was put back; the attempt is not charged.",
    ] {
        assert!(out.contains(expected), "`{expected}`\n{}", ran.output());
    }
    assert!(!out.contains("may not change at"), "nothing put back\n{}", ran.output());
    assert!(chain.supervisor_reverts().is_empty(), "nothing charged\n{}", chain.journal());
    let spawns = chain.spawns();
    assert_eq!(
        spawns.get(1).map(String::as_str),
        Some("ss.1.1 review visit=1 attempt=1"),
        "the reset stood and 1.1 ran again: {spawns:#?}"
    );
    assert!(portable(&chain.section("1.1")).contains("\n**State:** completed\n"));
    assert_success(&ran.run);
}
