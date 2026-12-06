//! Which lines of a held step the run guards is the parser's answer: an
//! indented or repeated `**State:**`, `**Prior:**` or `**Assignee:**` line
//! that changes what the parser reads is put back, every copy of it, and
//! spacing the parser does not read is no edit at all (agent-grounds/rhei#791).
//! §FS-rhei-supervisor-rewrite.2

use super::supervisor_rewrite_support::*;
use super::*;

/// The chain, run with a supervisor that applies `edit` to `local` on its
/// second visit; the visit's put-back names `item` and the run then finishes.
fn put_back(name: &str, local: &str, old: &str, new: &str, item: &str) -> Chain {
    let edit =
        format!("if visit == 2 and attempt == 1:\n    replace_in({local:?}, {old:?}, {new:?})");
    let chain = Chain::new(name, Machine::Example, &edit);
    let ran = chain.run(&[]);
    for expected in [item, "attempt 1 of 2 spent"] {
        assert!(ran.combined().contains(expected), "`{expected}`\n{}", ran.output());
    }
    assert_eq!(chain.supervisor_reverts().len(), 1, "{}", chain.journal());
    assert_success(&ran.run);
    assert_task_state(&chain.ws, &chain.machine, "1", "completed");
    chain
}

/// An indented `**Assignee:**` is a claim to the parser: kept, it would strand
/// `1.3` and its supervisor, so it is put back like an unindented one.
// §FS-rhei-supervisor-rewrite.2 §FS-rhei-supervision.3.2
#[test]
fn an_indented_assignee_on_an_untouched_step_is_put_back() {
    let new = "**Prior:** Task 1.2\n  **Assignee:** someone\n";
    let chain = put_back(
        "indented-assignee",
        "1.3",
        "**Prior:** Task 1.2\n",
        new,
        "Task ss.1.3's **Assignee:** line.",
    );
    assert!(!chain.section("1.3").contains("**Assignee:**"), "{}", chain.file());
}

/// A second `**State:**` line wins in the parser, so a hand-added
/// `**State:** cancelled` under `1.4`'s own is a hand-cancel and is put back.
// §FS-rhei-supervisor-rewrite.2 §FS-rhei-supervisor-rewrite.8
#[test]
fn a_second_state_line_on_an_untouched_step_is_put_back() {
    let new = "**State:** fix\n**State:** cancelled\n";
    let chain =
        put_back("second-state", "1.4", "**State:** fix\n", new, "Task ss.1.4's **State:** line.");
    let fix = chain.section("1.4");
    assert_eq!(fix.matches("**State:**").count(), 1, "{fix}");
    assert!(fix.contains("\n**State:** completed\n"), "1.4 ran:\n{fix}");
}

/// Prior lines add up in the parser, so a second one on `1.2` naming `1.3`
/// would close a cycle; it is put back and the chain runs.
// §FS-rhei-supervisor-rewrite.2 §FS-rhei-supervisor-rewrite.8
#[test]
fn a_second_prior_line_on_an_untouched_step_is_put_back() {
    let new = "**Prior:** Task 1.1\n**Prior:** Task 1.3\n";
    let chain = put_back(
        "second-prior",
        "1.2",
        "**Prior:** Task 1.1\n",
        new,
        "Task ss.1.2's **Prior:** line.",
    );
    assert!(!chain.section("1.2").contains("Task 1.3"), "{}", chain.file());
}

/// The parser keeps every Prior entry, so naming `1.2` twice on `1.3` is a
/// change, put back and charged like any other, and the chain runs.
// §FS-rhei-supervisor-rewrite.2 §FS-rhei-supervisor-rewrite.8
#[test]
fn a_repeated_prior_id_on_an_untouched_step_is_put_back() {
    let new = "**Prior:** 1.2, Task 1.2\n";
    let chain = put_back(
        "repeated-prior",
        "1.3",
        "**Prior:** Task 1.2\n",
        new,
        "Task ss.1.3's **Prior:** line.",
    );
    assert!(chain.section("1.3").contains("\n**Prior:** Task 1.2\n"), "{}", chain.file());
}

/// An indented Prior in place of `1.3`'s own is put back, and the indented
/// line is gone from the file rather than left beside the one written back.
// §FS-rhei-supervisor-rewrite.2 §FS-rhei-supervisor-rewrite.8
#[test]
fn an_indented_prior_in_place_of_the_spawn_one_is_put_back_and_removed() {
    let new = " **Prior:** Task 1.1\n";
    let chain = put_back(
        "indented-prior",
        "1.3",
        "**Prior:** Task 1.2\n",
        new,
        "Task ss.1.3's **Prior:** line.",
    );
    let review = chain.section("1.3");
    assert!(review.contains("\n**Prior:** Task 1.2\n"), "{review}");
    assert!(!review.contains("Task 1.1"), "the indented line is gone:\n{review}");
}

/// A trailing space on a Prior line parses the same, so it is no edit: nothing
/// is put back and nothing is charged.
// §FS-rhei-supervisor-rewrite.2
#[test]
fn a_trailing_space_on_a_prior_line_is_no_edit() {
    let chain = Chain::new(
        "trailing-space",
        Machine::Example,
        r#"if visit == 2 and attempt == 1:
    replace_in('1.3', '**Prior:** Task 1.2\n', '**Prior:** Task 1.2 \n')"#,
    );
    let ran = chain.run(&[]);
    assert!(!ran.combined().contains("may not change"), "{}", ran.output());
    assert!(chain.supervisor_reverts().is_empty(), "{}", chain.journal());
    assert!(chain.section("1.3").contains("\n**Prior:** Task 1.2 \n"), "{}", chain.file());
    assert_success(&ran.run);
    assert_task_state(&chain.ws, &chain.machine, "1", "completed");
}

/// A hand-cancel of the untouched `1.4` with a hand-added result link: the
/// link goes back with the State line, so the plan the put-back leaves loads,
/// the attempt is charged, and the run goes on to finish the chain.
// §FS-rhei-supervisor-rewrite.2 §FS-rhei-supervisor-rewrite.8 §FS-rhei-supervisor-rewrite.9
#[test]
fn a_hand_added_result_link_goes_back_with_the_hand_moved_state() {
    let chain = Chain::new(
        "hand-cancel-link",
        Machine::Example,
        r#"if visit == 2 and attempt == 1:
    replace_in('1.4', '**State:** fix\n', '**State:** cancelled\n')
    append_text('\n> **Result:** [ss.1.4](runtime/results/ss.1.4.md)\n')
    write(root / 'runtime' / 'results' / 'ss.1.4.md', 'not needed\n')"#,
    );
    let ran = chain.run(&[]);
    let out = ran.combined();
    for expected in ["Task ss.1.4's **State:** line.", "attempt 1 of 2 spent"] {
        assert!(out.contains(expected), "`{expected}`\n{}", ran.output());
    }
    assert!(!out.contains("VALIDATION ERROR"), "the plan loads\n{}", ran.output());

    // What the retry found: 1.4 as it was at spawn, without the link.
    let retry = std::fs::read_to_string(chain.dir.join("left-2-2.md")).expect("the retry ran");
    let fix = Chain::section_in(&retry, "1.4").expect("1.4 is there");
    assert!(fix.contains("\n**State:** fix\n"), "{fix}");
    assert!(!fix.contains("> **Result:**"), "the link went back with the State line:\n{fix}");
    assert_success(&ran.run);
    assert_task_state(&chain.ws, &chain.machine, "1", "completed");
    assert_task_state(&chain.ws, &chain.machine, "1.4", "completed");
}
