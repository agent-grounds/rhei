//! A supervisor re-scopes a step nothing has acted on, and the run puts back
//! what a supervisor may not change (agent-grounds/rhei#791).
//!
//! Each scenario runs the chain of `examples/subtree-supervision/` with a
//! scripted supervisor that edits on its second visit, after `1.1` finished.
//! §FS-rhei-supervisor-rewrite

use super::supervisor_rewrite_support::*;
use super::worker_edit_revert_support::portable;
use super::*;

/// The rewrite of `1.2` the ticket asks for, and one of `1.3`.
const REWRITE_BOTH: &str = r#"if visit == 2 and attempt == 1:
    rewrite('1.2', 'Make the lexer reject an unterminated string',
            'Return a diagnostic instead of panicking. The parser needs no change.')
    rewrite('1.3', 'Re-review the lexer', 'Read the lexer after the fix.')"#;

/// A rewrite of two untouched steps stands: ids, `**State:**` and `**Prior:**`
/// lines intact, `rhei list` shows the new titles, nothing is put back or
/// charged, and the release self-loop fires. Live today: it guards against a
/// check that puts back more than §FS-rhei-supervisor-rewrite.5 allows.
// §FS-rhei-supervisor-rewrite.1 §FS-rhei-supervisor-rewrite.5
#[test]
fn a_rewrite_of_untouched_steps_stands_and_releases_the_subtree() {
    let chain = Chain::new("stands", Machine::Example, REWRITE_BOTH);
    let ran = chain.run(&[]);

    let fix = chain.section("1.2");
    assert!(fix.starts_with(&format!("#### Task 1.2: {LEXER_TITLE}\n")), "got:\n{fix}");
    assert!(fix.contains("\n**State:** completed\n"), "1.2 kept its State line and ran:\n{fix}");
    assert!(fix.contains("\n**Prior:** Task 1.1\n"), "got:\n{fix}");
    assert!(fix.contains(LEXER_BODY), "got:\n{fix}");
    let review = chain.section("1.3");
    assert!(review.starts_with("#### Task 1.3: Re-review the lexer\n"), "got:\n{review}");
    assert!(review.contains("\n**Prior:** Task 1.2\n"), "got:\n{review}");

    let list = chain.cli("list", &[]);
    assert!(list.stdout.contains(LEXER_TITLE), "rhei list shows the new title:\n{}", list.stdout);
    assert!(list.stdout.contains("Re-review the lexer"), "{}", list.stdout);

    let out = ran.combined();
    assert!(!out.contains("may not change"), "nothing is put back\n{}", ran.output());
    assert!(chain.supervisor_reverts().is_empty(), "nothing charged\n{}", chain.journal());
    let spawns = chain.spawns();
    let second = spawns.iter().position(|l| l == "ss.1 supervising visit=2 attempt=1");
    assert_eq!(
        second.and_then(|at| spawns.get(at + 1)).map(String::as_str),
        Some("ss.1.2 fix visit=1 attempt=1"),
        "the release self-loop fired after the rewriting visit: {spawns:#?}"
    );
    assert_success(&ran.run);
    assert_task_state(&chain.ws, &chain.machine, "1", "completed");
}

/// The ticket's own case: beside the rewrite of `1.2`, the same visit rewires
/// `1.3`'s `**Prior:**` to `Task 1.1`. Only the Prior is put back, the rewrite
/// stays, the attempt is charged with no transition, the operator and the retry
/// are told, and the reverted-text file keeps what the supervisor wrote.
// §FS-rhei-supervisor-rewrite.2 §FS-rhei-supervisor-rewrite.8 §FS-rhei-supervisor-rewrite.9
// §FS-rhei-supervisor-rewrite.10
#[test]
#[ignore = "red until #791: a rewired Prior on an untouched step is put back and the attempt charged; implement removes this"]
fn a_rewired_prior_is_put_back_and_the_rewrite_beside_it_is_kept() {
    let chain = Chain::new(
        "prior",
        Machine::Example,
        r#"if visit == 2 and attempt == 1:
    rewrite('1.2', 'Make the lexer reject an unterminated string',
            'Return a diagnostic instead of panicking. The parser needs no change.')
    replace_in('1.3', '**Prior:** Task 1.2\n', '**Prior:** Task 1.1\n')"#,
    );
    let ran = chain.run(&[]);

    let review = chain.section("1.3");
    assert!(review.contains("\n**Prior:** Task 1.2\n"), "the Prior is put back:\n{review}");
    let fix = chain.section("1.2");
    assert!(fix.starts_with(&format!("#### Task 1.2: {LEXER_TITLE}\n")), "kept:\n{fix}");

    let line = chain.heading_line_left(2, 1, "1.3");
    let out = ran.combined();
    for expected in [
        format!("warning: Task ss.1's visit changed what a supervisor may not change at {TASK_FILE}:{line}:"),
        "Task ss.1.3's **Prior:** line.".to_string(),
        "Put those back as they were before this attempt and kept its other edits; attempt 1 of 2 spent.".to_string(),
        "What it wrote is runtime/logs/task-ss.1-supervising-2.reverted.md".to_string(),
        PUT_BACK_HELP.to_string(),
    ] {
        assert!(out.contains(&expected), "the warning carries `{expected}`\n{}", ran.output());
    }

    // No transition fired: the next spawn is the same visit's second attempt.
    let spawns = chain.spawns();
    let first = spawns.iter().position(|l| l == "ss.1 supervising visit=2 attempt=1");
    assert_eq!(
        first.and_then(|at| spawns.get(at + 1)).map(String::as_str),
        Some("ss.1 supervising visit=2 attempt=2"),
        "{spawns:#?}"
    );
    let retry = chain.prompt("ss.1", 2, 2);
    let sentence = "Its edit changed what a supervisor may not change \u{2014} Task ss.1.3's \
                    `**Prior:**` line \u{2014} so the run put those back and kept its other edits; \
                    what it wrote is in `runtime/logs/task-ss.1-supervising-2.reverted.md`.";
    assert!(portable(&retry).contains(sentence), "the retry is told:\n{retry}");

    let reverted = chain.runtime_file("runtime/logs/task-ss.1-supervising-2.reverted.md");
    assert!(reverted.contains("**Prior:** Task 1.1"), "the supervisor's text is kept:\n{reverted}");
    assert!(reverted.contains(LEXER_TITLE), "got:\n{reverted}");
    assert_eq!(
        chain.supervisor_reverts(),
        vec![format!("{TASK_FILE}:{line}")],
        "{}",
        chain.journal()
    );
    let record = supervisor_record(&chain, 2);
    assert!(
        record["put_back"]["text"]
            .as_str()
            .is_some_and(|t| portable(t).ends_with("task-ss.1-supervising-2.reverted.md")),
        "the spawn record carries the put-back: {record:#}"
    );
    assert_success(&ran.run);
    assert_task_state(&chain.ws, &chain.machine, "1", "completed");
}

/// An edit to the finished `1.1` is put back as a whole section; the rewrite of
/// `1.2` in the same visit is kept.
// §FS-rhei-supervisor-rewrite.3 §FS-rhei-supervisor-rewrite.5 §FS-rhei-supervisor-rewrite.8
#[test]
#[ignore = "red until #791: an edit to a step with history is put back whole; implement removes this"]
fn an_edit_to_a_finished_step_is_put_back_whole() {
    let chain = Chain::new(
        "history",
        Machine::Example,
        r#"if visit == 2 and attempt == 1:
    rewrite('1.2', 'Make the lexer reject an unterminated string',
            'Return a diagnostic instead of panicking. The parser needs no change.')
    replace_in('1.1', 'Read the parser and write findings.', 'Read the lexer instead.')"#,
    );
    let ran = chain.run(&[]);

    let finished = chain.section("1.1");
    assert!(finished.contains("Read the parser and write findings."), "put back:\n{finished}");
    assert!(!finished.contains("Read the lexer instead."), "got:\n{finished}");
    let fix = chain.section("1.2");
    assert!(fix.starts_with(&format!("#### Task 1.2: {LEXER_TITLE}\n")), "kept:\n{fix}");
    let line = chain.heading_line_left(2, 1, "1.1");
    let out = ran.combined();
    for expected in [
        format!("changed what a supervisor may not change at {TASK_FILE}:{line}:"),
        "Task ss.1.1, which has history.".to_string(),
        "attempt 1 of 2 spent".to_string(),
    ] {
        assert!(out.contains(&expected), "the warning carries `{expected}`\n{}", ran.output());
    }
    assert_success(&ran.run);
}

/// A supervising visit is told what it may rewrite: the permission sentence,
/// the supervising trail bullet with where its own body ends, and the map's
/// `(untouched)` marks on exactly the steps the check treats as untouched. A
/// worker that is not supervising keeps today's trail text.
// §FS-rhei-supervisor-rewrite.13 §FS-rhei-supervisor-rewrite.3 §FS-rhei-supervisor-rewrite.14
#[test]
#[ignore = "red until #791: the supervising prompt grants the rewrite and marks untouched steps; implement removes this"]
fn the_supervising_prompt_grants_the_rewrite_and_marks_the_untouched_steps() {
    let chain = Chain::new("prompt", Machine::Example, "pass");
    let ran = chain.run(&[]);
    assert_success(&ran.run);

    let first = portable(&chain.prompt("ss.1", 1, 1));
    for expected in [
        "You may also rewrite the title and body of a descendant marked `(untouched)` under \
         `## Child Tasks`, in place, keeping its heading id and its `**State:**`, `**Prior:**` \
         and `**Assignee:**` lines as they are; the run puts back any other change to a \
         descendant and spends the attempt.",
        "and append child tasks under your own task, and rewrite the title and body of a \
         descendant marked `(untouched)`. Your own body ends at your first child's heading: \
         text added at the end of the file lands in the last descendant's section. Do not edit \
         any heading id, `**State:**`, `**Prior:**` or `**Assignee:**` line, or any other \
         task's body: the run puts back such a change, keeps the rest, and spends the attempt.",
    ] {
        assert!(first.contains(expected), "visit 1 carries `{expected}`:\n{first}");
    }
    let marks = |visit: u32| -> Vec<String> {
        let prompt = chain.prompt("ss.1", visit, 1);
        prompt
            .lines()
            .skip_while(|line| *line != "## Child Tasks")
            .skip(1)
            .skip_while(|line| line.is_empty())
            .take_while(|line| line.starts_with("- "))
            .map(str::to_string)
            .collect()
    };
    assert_eq!(
        marks(1),
        vec![
            "- Task ss.1.1: Review parser [review] (untouched)",
            "- Task ss.1.2: Fix findings [fix] (untouched)",
            "- Task ss.1.3: Re-review [review] (untouched)",
            "- Task ss.1.4: Fix remaining [fix] (untouched)",
        ]
    );
    assert_eq!(
        marks(2),
        vec![
            "- Task ss.1.1: Review parser [completed]",
            "- Task ss.1.2: Fix findings [fix] (untouched)",
            "- Task ss.1.3: Re-review [review] (untouched)",
            "- Task ss.1.4: Fix remaining [fix] (untouched)",
        ]
    );
    assert_eq!(
        marks(3),
        vec![
            "- Task ss.1.1: Review parser [completed]",
            "- Task ss.1.2: Fix findings [completed]",
            "- Task ss.1.3: Re-review [review] (untouched)",
            "- Task ss.1.4: Fix remaining [fix] (untouched)",
        ]
    );

    // A worker that is not supervising reads today's bullet, byte for byte.
    let worker = chain.prompt("ss.1.1", 1, 1);
    assert!(
        worker.contains("and append child tasks under your own task. Do not edit `**State:**` lines or any other task's body."),
        "got:\n{worker}"
    );
    assert!(!worker.contains("(untouched)"), "got:\n{worker}");
}
