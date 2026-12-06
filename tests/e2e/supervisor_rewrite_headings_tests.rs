//! A heading the parser reads as a node starts a section for the check too: an
//! indented heading, or one with a tab in it, is the same step retitled, and a
//! child appended under such a heading is an appended child. Nothing of either
//! is put back or charged, and a forbidden edit beside one is put back alone
//! (agent-grounds/rhei#791). §FS-rhei-supervisor-rewrite.4
//!
//! Each scenario asserts what the supervising attempt owns and stops there; the
//! plan writers' reading of such a heading is pinned by
//! `node_heading_whitespace_tests`.

use super::supervisor_rewrite_support::*;

/// What `1.2`'s spawn finds is the plan the supervisor's second visit left.
const OBSERVE_1_2: &str = "if task == 'ss.1.2':\n    observe()";

/// The chain, run with a supervisor that does `edit` on its second visit, and
/// what `1.2`'s spawn then found: the task file and the `rhei` calls it made.
fn after_visit_two(name: &str, edit: &str) -> (Chain, Ran, String, String) {
    let supervisor = format!("if visit == 2 and attempt == 1:\n    {edit}");
    let chain = Chain::observing(name, &supervisor, OBSERVE_1_2);
    let ran = chain.run(&[]);
    let (plan, calls) = chain.observed("ss.1.2", 1, 1);
    (chain, ran, plan, calls)
}

/// Nothing was put back and nothing charged: no warning, no revert, and the
/// step the visit released spawned straight after it, with no retry between.
fn assert_nothing_put_back(chain: &Chain, ran: &Ran) {
    for warning in ["may not change", "could not read"] {
        assert!(!ran.combined().contains(warning), "`{warning}`\n{}", ran.output());
    }
    assert!(chain.supervisor_reverts().is_empty(), "{}", chain.journal());
    let spawns = chain.spawns();
    assert_eq!(
        spawns[..4],
        [
            "ss.1 supervising visit=1 attempt=1",
            "ss.1.1 review visit=1 attempt=1",
            "ss.1 supervising visit=2 attempt=1",
            "ss.1.2 fix visit=1 attempt=1",
        ],
        "{spawns:#?}"
    );
}

/// `1.3` retitled under `heading`: a rewrite of the untouched step, its State
/// and Prior kept, one copy of it in the file, and `rhei list` reading it.
fn retitled(name: &str, heading: &str) {
    let edit = format!("replace_in('1.3', '#### Task 1.3: Re-review\\n', {heading:?})");
    let (chain, ran, plan, calls) = after_visit_two(name, &edit);
    assert_nothing_put_back(&chain, &ran);
    let review = Chain::section_in(&plan, "1.3").expect("1.3 is there");
    let body = "**State:** review\n**Prior:** Task 1.2\n\nRe-read the parser after the first fix pass.\n\n";
    assert_eq!(review, format!("{heading}{body}"), "{plan}");
    assert_eq!(plan.matches("1.3: Re-review").count(), 1, "no second 1.3:\n{plan}");
    assert!(calls.contains("\nexit 0\n"), "{calls}");
    assert!(calls.contains("Task ss.1.3: Re-review the lexer [review] (prior: ss.1.2)"), "{calls}");
    // Stops at what the supervising attempt owns.
}

// §FS-rhei-supervisor-rewrite.4 §FS-rhei-supervisor-rewrite.2
#[test]
fn an_indented_heading_on_an_untouched_step_is_its_rewrite() {
    retitled("indented-heading", "  #### Task 1.3: Re-review the lexer\n");
}

// §FS-rhei-supervisor-rewrite.4 §FS-rhei-supervisor-rewrite.2
#[test]
fn a_tab_after_the_hashes_is_the_same_step_retitled() {
    retitled("tab-heading", "####\tTask 1.3: Re-review the lexer\n");
}

// §FS-rhei-supervisor-rewrite.4 §FS-rhei-supervisor-rewrite.2
#[test]
fn a_tab_before_the_id_is_the_same_step_retitled() {
    retitled("tab-before-id", "#### Task\t1.3: Re-review the lexer\n");
}

/// A child appended under an indented heading is appended: the step above it
/// keeps its Prior, and so does the child.
// §FS-rhei-supervisor-rewrite.1 §FS-rhei-supervisor-rewrite.4
#[test]
fn a_child_appended_under_an_indented_heading_is_appended() {
    let child =
        "\n #### Task 1.5: Follow-up\n**State:** fix\n**Prior:** Task 1.4\n\nDo the follow-up.\n";
    let (chain, ran, plan, calls) =
        after_visit_two("appended-indented", &format!("append_text({child:?})"));
    assert_nothing_put_back(&chain, &ran);
    let fix = Chain::section_in(&plan, "1.4").expect("1.4 is there");
    assert!(fix.contains("\n**Prior:** Task 1.3\n"), "{plan}");
    let follow_up = Chain::section_in(&plan, "1.5").expect("1.5 is there");
    assert!(follow_up.contains("\n**Prior:** Task 1.4\n"), "{plan}");
    assert!(calls.contains("Task ss.1.4: Fix remaining [fix] (prior: ss.1.3)"), "{calls}");
    assert!(calls.contains("Task ss.1.5: Follow-up [fix] (prior: ss.1.4)"), "{calls}");
    // Stops at what the supervising attempt owns.
}

/// Beside an indented heading, a removed Prior on `1.2` is put back and
/// charged; `1.3`, indented and retitled, is left as the visit wrote it, and
/// the plan the retry finds loads.
// §FS-rhei-supervisor-rewrite.8 §FS-rhei-supervisor-rewrite.9
#[test]
fn a_forbidden_edit_beside_an_indented_heading_is_put_back_alone() {
    let heading = "  #### Task 1.3: Re-review the lexer\n";
    let supervisor = format!(
        "if visit == 2 and attempt == 1:\n    \
         replace_in('1.2', '**Prior:** Task 1.1\\n', '')\n    \
         replace_in('1.3', '#### Task 1.3: Re-review\\n', {heading:?})\n\
         if visit == 2 and attempt == 2:\n    observe()"
    );
    let chain = Chain::observing("beside-indented", &supervisor, "");
    let ran = chain.run(&[]);
    let out = ran.combined();
    for expected in ["         Task ss.1.2's **Prior:** line.\n", "attempt 1 of 2 spent"] {
        assert!(out.contains(expected), "`{expected}`\n{}", ran.output());
    }
    for item in ["Task ss.1.3's", "Task ss.1.3, which"] {
        assert!(!out.contains(item), "1.3 is none of the put-back\n{}", ran.output());
    }
    assert_eq!(chain.supervisor_reverts().len(), 1, "{}", chain.journal());

    let (plan, calls) = chain.observed("ss.1", 2, 2);
    let fix = Chain::section_in(&plan, "1.2").expect("1.2 is there");
    assert!(fix.contains("\n**State:** fix\n**Prior:** Task 1.1\n"), "{plan}");
    let review = Chain::section_in(&plan, "1.3").expect("1.3 is there");
    assert!(
        review.starts_with(&format!("{heading}**State:** review\n**Prior:** Task 1.2\n")),
        "{plan}"
    );
    assert_eq!(plan.matches("1.3: Re-review").count(), 1, "no second 1.3:\n{plan}");
    assert!(calls.contains("\nexit 0\n"), "the plan loads:\n{calls}");
    assert!(calls.contains("Task ss.1.2: Fix findings [fix] (prior: ss.1.1)"), "{calls}");
    assert!(calls.contains("Task ss.1.3: Re-review the lexer [review] (prior: ss.1.2)"), "{calls}");
    // Stops at what the supervising attempt owns.
}
