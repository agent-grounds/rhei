//! When "untouched" is judged, which check runs first, where the supervisor's
//! own body ends, and a supervising exit held under `--parallel`
//! (agent-grounds/rhei#791).
//! §FS-rhei-supervisor-rewrite

use super::supervisor_rewrite_support::*;
use super::worker_edit_revert_support::portable;
use super::*;

/// In a machine that declares the brief as a required input, a step briefed at
/// visit 1 is not marked at visit 2 and its rewrite is put back whole; a step
/// briefed in the same visit as its rewrite is marked and the rewrite stands,
/// because untouched is judged when the attempt spawns.
// §FS-rhei-supervisor-rewrite.3 §FS-rhei-supervisor-rewrite.13
#[test]
fn a_step_briefed_at_an_earlier_visit_is_touched_and_one_briefed_now_is_not() {
    let chain = Chain::new(
        "briefed",
        Machine::BriefDeclared,
        r#"if visit == 1:
    brief('1.2', 'Fix what the review finds.\n')
if visit == 2 and attempt == 1:
    rewrite('1.2', 'Make the lexer reject an unterminated string',
            'Return a diagnostic instead of panicking. The parser needs no change.')
    brief('1.4', 'Fix what the re-review finds in the lexer.\n')
    rewrite('1.4', 'Fix what remains in the lexer', 'Apply the second review to the lexer.')"#,
    );
    let ran = chain.run(&[]);

    let second = chain.prompt("ss.1", 2, 1);
    for expected in [
        "- Task ss.1.2: Fix findings [fix]\n",
        "- Task ss.1.3: Re-review [review] (untouched)\n",
        "- Task ss.1.4: Fix remaining [fix] (untouched)\n",
    ] {
        assert!(second.contains(expected), "the map carries `{expected}`:\n{second}");
    }
    let briefed = chain.section("1.2");
    assert!(briefed.starts_with("#### Task 1.2: Fix findings\n"), "put back:\n{briefed}");
    let now = chain.section("1.4");
    assert!(now.starts_with("#### Task 1.4: Fix what remains in the lexer\n"), "kept:\n{now}");
    for expected in ["Task ss.1.2, which has history.", "attempt 1 of 2 spent"] {
        assert!(ran.combined().contains(expected), "`{expected}`\n{}", ran.output());
    }
    assert_success(&ran.run);
    assert_task_state(&chain.ws, &chain.machine, "1", "completed");
}

/// A visit that both breaks the plan's load and rewires a Prior gets today's
/// whole-region restore, charged once, and no put-back on top. Live today: it
/// guards the order of the two checks.
// §FS-rhei-supervisor-rewrite.7 §FS-rhei-run.3.7.3 §FS-rhei-run.3.7.4
#[test]
fn a_visit_that_breaks_the_load_gets_the_whole_restore_charged_once() {
    let chain = Chain::new(
        "load-first",
        Machine::Example,
        r#"if visit == 2 and attempt == 1:
    replace_in('1.3', '**Prior:** Task 1.2\n', '**Prior:** Task 1.1\n')
    append_text('\n#### Notes\n\nThe lexer panics, not the parser.\n')"#,
    );
    let ran = chain.run(&[]);
    let out = ran.combined();

    assert!(
        out.contains("Task ss.1's edit to its own task body broke the plan at"),
        "{}",
        ran.output()
    );
    assert_eq!(out.matches("attempt 1 of 2 spent").count(), 1, "charged once\n{}", ran.output());
    assert!(!out.contains("may not change"), "no put-back on top\n{}", ran.output());
    assert_eq!(chain.supervisor_reverts().len(), 1, "{}", chain.journal());
    let review = chain.section("1.3");
    assert!(review.contains("\n**Prior:** Task 1.2\n"), "restored with the region:\n{review}");
    assert!(!chain.file().contains("#### Notes"), "{}", chain.file());
    assert_success(&ran.run);
}

/// Note 4: the supervisor's own body ends at its first child's heading, so a
/// closing paragraph appended at the end of its file on the last visit lands in
/// `1.4`'s section. `1.4` has history, so the paragraph is put back and the
/// attempt is charged; the retry finishes.
// §FS-rhei-supervisor-rewrite.4 §FS-rhei-supervisor-rewrite.9
#[test]
fn a_paragraph_appended_at_the_end_of_the_file_lands_in_the_last_step() {
    const CLOSING: &str = "All four steps are closed; the lexer now rejects unterminated strings.";
    let chain = Chain::new(
        "end-of-file",
        Machine::Example,
        &format!(
            r#"if visit == 5 and attempt == 1:
    append_text('\n{CLOSING}\n')"#
        ),
    );
    let ran = chain.run(&[]);

    assert!(!chain.file().contains(CLOSING), "put back:\n{}", chain.file());
    let line = chain.heading_line_left(5, 1, "1.4");
    for expected in [
        format!("changed what a supervisor may not change at {TASK_FILE}:{line}:"),
        "Task ss.1.4, which has history.".to_string(),
        "attempt 1 of 2 spent".to_string(),
        "runtime/logs/task-ss.1-supervising-5.reverted.md".to_string(),
    ] {
        assert!(ran.combined().contains(&expected), "`{expected}`\n{}", ran.output());
    }
    assert!(
        chain.spawns().iter().any(|l| l == "ss.1 supervising visit=5 attempt=2"),
        "no transition fired on the charged attempt: {:#?}",
        chain.spawns()
    );
    assert_success(&ran.run);
    assert_task_state(&chain.ws, &chain.machine, "1", "completed");
}

/// Note 6: under `--parallel`, the supervisor exits while an unrelated `Task 2`
/// it ran beside has broken the plan in its own region and is still running, so
/// the supervisor's completion is held. When Task 2 exits and its region is
/// restored, the held completion settles on the restored plan, and the check
/// still runs there: the supervisor's rewired Prior is put back and charged.
// §FS-rhei-supervisor-rewrite.11 §FS-rhei-run.3.7.5
#[test]
fn a_supervising_exit_held_under_parallel_is_checked_when_it_settles() {
    let chain = Chain::with_unrelated(
        "held-exit",
        r#"if visit == 1 and attempt == 1:
    replace_in('1.3', '**Prior:** Task 1.2\n', '**Prior:** Task 1.1\n')
    write(here / 'supervisor-edited', 'x')
    deadline = time.time() + 15
    while not (here / 'unrelated-broke').exists() and time.time() < deadline:
        time.sleep(0.05)
    write(here / 'supervisor-exited', 'x')"#,
        r#"if attempt == 1:
    deadline = time.time() + 15
    while not (here / 'supervisor-edited').exists() and time.time() < deadline:
        time.sleep(0.05)
    append(root / 'tasks' / '02-unrelated.md', '\n#### Visit 1 (cover)\n\nA note.\n')
    write(here / 'unrelated-broke', 'x')
    deadline = time.time() + 15
    while not (here / 'supervisor-exited').exists() and time.time() < deadline:
        time.sleep(0.05)
    time.sleep(1)"#,
    );
    let ran = chain.run(&["--parallel", "2"]);
    let out = ran.combined();

    assert!(
        out.contains(
            "Task ss.2's edit to its own task body broke the plan at tasks/02-unrelated.md"
        ),
        "Task 2's own restore happened first\n{}",
        ran.output()
    );
    let review = chain.section("1.3");
    assert!(review.contains("\n**Prior:** Task 1.2\n"), "the held exit was checked:\n{review}");
    for expected in [
        "Task ss.1's visit changed what a supervisor may not change at",
        "Task ss.1.3's **Prior:** line.",
    ] {
        assert!(out.contains(expected), "`{expected}`\n{}", ran.output());
    }
    assert_eq!(chain.supervisor_reverts().len(), 1, "{}", chain.journal());
    // The halted visit's record keeps the put-back for the next run's retry. §FS-rhei-supervisor-rewrite.10
    let record = supervisor_record(&chain, 1);
    assert!(
        record["put_back"]["text"]
            .as_str()
            .is_some_and(|t| portable(t).ends_with("task-ss.1-supervising.reverted.md")),
        "the spawn record carries the put-back: {record:#}"
    );
    // Both culprits were charged in one pass and nothing else moved, so their
    // retries are the next run's. §FS-rhei-run.3.6 §FS-rhei-run.3.7.4
    let second = chain.run(&["--parallel", "2"]);
    assert_success(&second.run);
    assert_task_state(&chain.ws, &chain.machine, "1", "completed");
}

/// After the last step finished, the supervisor appends a follow-up step with
/// the usual blank line before its heading. That blank line falls in the
/// finished step's section by position only, so nothing is put back, nothing
/// is charged, and the follow-up runs.
// §FS-rhei-supervisor-rewrite.4 §FS-rhei-supervisor-rewrite.1
#[test]
fn a_step_appended_after_the_finished_last_step_is_no_edit_to_it() {
    let chain = Chain::new(
        "append-after-finished",
        Machine::Example,
        r#"if visit == 5 and attempt == 1:
    append_text('\n#### Task 1.5: Follow-up\n**State:** fix\n**Prior:** Task 1.4\n\nDo the follow-up.\n')"#,
    );
    let ran = chain.run(&[]);
    assert!(!ran.combined().contains("may not change"), "{}", ran.output());
    assert!(chain.supervisor_reverts().is_empty(), "nothing charged\n{}", chain.journal());
    let spawns = chain.spawns();
    assert!(spawns.iter().any(|l| l == "ss.1.5 fix visit=1 attempt=1"), "1.5 runs: {spawns:#?}");
    assert!(!spawns.iter().any(|l| l == "ss.1 supervising visit=5 attempt=2"), "{spawns:#?}");
    assert_success(&ran.run);
    assert_task_state(&chain.ws, &chain.machine, "1.5", "completed");
    assert_task_state(&chain.ws, &chain.machine, "1", "completed");
}
