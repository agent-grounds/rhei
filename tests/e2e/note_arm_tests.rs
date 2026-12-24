// agent-grounds/rhei#897, at the verb: `--arm` names a fan-out arm's own slot,
// and `--strike` / `--restate` take an entry by the token the block prints.
//
// Its own part beside `note_fanout_tests.rs`: that file drives the arms through
// a real `rhei run`; these call the verb directly with `RHEI_TASK_ID` set, the
// way `note_command_tests.rs` does, so each rule is read on its own.

// §FS-rhei-note.1 §FS-rhei-note.2 §FS-rhei-note.3.2 §FS-rhei-note.4 §FS-rhei-note.5

use std::fs;

use super::note_store_support::*;
use super::*;

const ALPHA: &str = "alpha: section 2 states the profiling overhead with no baseline.";
const BETA: &str = "beta: figure 1 motivates with an example never measured.";
const OWN: &str = "The task's own fact, written from a state that does not fan out.";

/// The project's note store, or `""` before anything was written.
fn store(root: &Path) -> String {
    fs::read_to_string(root.join("runtime/notes.md")).unwrap_or_default()
}

/// What a first record by `writer` prints. §FS-rhei-note.5
fn noted(writer: &str) -> String {
    format!("noted as {writer} \u{2014} 1 line, composed into later prompts from now on\n")
}

/// The `### Project Notes` block of the prompt the fixture's next ticket is given.
fn next_ticket_notes(root: &Path) -> String {
    let peek = isolated_command(root)
        .current_dir(root)
        .args(["--state-machine", "states.yaml", "next", "--peek"])
        .output()
        .expect("rhei next --peek should run");
    let peek = CliRun::from(&peek);
    assert_success(&peek);
    without_project_notes(&peek.stdout).1.unwrap_or_else(|| "(no Project Notes block)".into())
}

/// §FS-rhei-note.2 §FS-rhei-note.3.2 §FS-rhei-note.5: two arms of `auth.2` and
/// the task itself are three writers with three slots, so none of the three
/// calls replaces anything. A duplicate is refused naming the arm that holds it.
/// A strike or a restate of `auth.2@<arm>` acts on that arm's entry alone, and a
/// bare `auth.2` names the task's own entry and no arm's (§FS-rhei-memory.4.2).
#[test]
fn an_arms_entry_is_its_own_and_is_named_by_its_writer_token() {
    let (_dir, root) = note_fixture("note-arm-token", None);

    let alpha = run_note(&root, &root, Some("auth.2"), &["--arm", "mock-alpha", ALPHA]);
    assert_success(&alpha);
    assert_eq!(alpha.stdout, noted("auth.2@mock-alpha"));

    // §FS-rhei-note.4: the duplicate's refusal names the arm whose entry it matched.
    let copy = run_note(&root, &root, Some("auth.2"), &["--arm", "mock-beta", ALPHA]);
    assert_eq!(copy.status.code(), Some(1), "a duplicate is a refusal; got:\n{}", copy.stderr);
    assert_stderr_contains(&copy, "auth.2@mock-alpha already left that entry");

    let beta = run_note(&root, &root, Some("auth.2"), &["--arm", "mock-beta", BETA]);
    assert_success(&beta);
    assert_eq!(beta.stdout, noted("auth.2@mock-beta"), "a sibling arm's entry is not its own");
    let own = run_note(&root, &root, Some("auth.2"), &[OWN]);
    assert_success(&own);
    assert_eq!(own.stdout, noted("auth.2"), "the task's own slot is not any arm's");

    let strike = run_note(&root, &root, Some("reporting.1"), &["--strike", "auth.2@mock-alpha"]);
    assert_success(&strike);
    assert_eq!(
        strike.stdout,
        "struck auth.2@mock-alpha \u{2014} out of composition; its bytes stay in runtime/notes.md\n"
    );
    let restate = run_note(&root, &root, Some("billing.1"), &["--restate", "auth.2@mock-beta"]);
    assert_success(&restate);
    assert_eq!(
        restate.stdout,
        "restated auth.2@mock-beta \u{2014} now the newest entry, and this task's slot is spent\n"
    );
    assert_eq!(
        store(&root),
        format!(
            "- [auth.2@mock-alpha] {ALPHA}\n- [auth.2@mock-beta] {BETA}\n- [auth.2] {OWN}\n\
             - [reporting.1 strikes auth.2@mock-alpha]\n- [billing.1 restates auth.2@mock-beta]\n"
        )
    );
    let block = next_ticket_notes(&root);
    let (beta_at, own_at) = (block.find(BETA), block.find(OWN));
    assert!(
        beta_at.is_some() && own_at.is_some() && beta_at < own_at && !block.contains(ALPHA),
        "struck alpha, restated beta newest, the task's own entry kept; got:\n{block}"
    );

    // A bare task id strikes the task's own entry and leaves its arms alone.
    assert_success(&run_note(&root, &root, Some("mentor.1.2"), &["--strike", "auth.2"]));
    let block = next_ticket_notes(&root);
    assert!(
        block.contains(&format!("- [auth.2@mock-beta] {BETA}\n")) && !block.contains(OWN),
        "a bare `--strike auth.2` must take the task's own entry and no arm's; got:\n{block}"
    );
}

/// §FS-rhei-note.1: the task part of `<task-id>@<identity>` is qualified the
/// way a bare task id is, and the identity is kept as written — the same token
/// the block prints, whichever spelling of the task the caller used.
#[test]
fn the_task_part_of_an_arms_token_is_qualified_like_a_task_id() {
    let dir = unique_temp_dir("note-arm-qualified");
    let root = dir.to_path_buf();
    write_fixture_file(
        &root,
        "n.rhei.md",
        "# Rhei: Qualify\n\n## Tasks\n\n### Task 1: One\n**State:** pending\n\n\
         ### Task 2: Two\n**State:** pending\n",
    );

    let strike = run_note(&root, &root, None, &["--task", "n.2", "--strike", "1@mock-alpha"]);
    assert_success(&strike);
    assert_eq!(
        strike.stdout,
        "struck n.1@mock-alpha \u{2014} out of composition; its bytes stay in runtime/notes.md\n"
    );
    assert_eq!(store(&root), "- [n.2 strikes n.1@mock-alpha]\n");

    let noted_by_local_id =
        run_note(&root, &root, None, &["--task", "1", "--arm", "mock-alpha", ALPHA]);
    assert_success(&noted_by_local_id);
    assert_eq!(noted_by_local_id.stdout, noted("n.1@mock-alpha"));
}

/// §FS-rhei-note.1 §FS-rhei-note.5.2: `--arm` is one id-shaped token. A good
/// one lands; an empty one, or one with whitespace, `@` or `]` in it, is usage
/// — exit 2, naming the flag, with nothing written.
#[test]
fn an_arm_is_one_id_shaped_token() {
    let (_dir, root) = note_fixture("note-arm-shape", None);

    let good =
        run_note(&root, &root, Some("auth.2"), &["--arm", "codex-xhigh-openai-gpt-5.6", ALPHA]);
    assert_success(&good);
    assert_eq!(good.stdout, noted("auth.2@codex-xhigh-openai-gpt-5.6"));
    let written = store(&root);

    for bad in ["", "mock alpha", " mock-alpha", "mock@alpha", "mock]alpha"] {
        let run = run_note(&root, &root, Some("auth.2"), &["--arm", bad, BETA]);
        assert_eq!(run.status.code(), Some(2), "--arm {bad:?} is usage; got:\n{}", run.stderr);
        assert_stderr_contains(&run, "--arm");
        assert_eq!(store(&root), written, "--arm {bad:?} must write nothing");
    }
}

/// §FS-rhei-note.1: `rhei note --help` lists `--arm`, so a caller can see that
/// an arm's slot is its own.
#[test]
fn note_help_lists_the_arm_flag() {
    let (_dir, root) = note_fixture("note-arm-help", None);
    let help = isolated_command(&root).current_dir(&root).args(["note", "--help"]).output();
    let help = CliRun::from(&help.expect("rhei note --help"));
    assert_success(&help);
    assert!(help.stdout.contains("--arm <IDENTITY>"), "got:\n{}", help.stdout);
}

/// A run's stderr with every run of whitespace collapsed, so a help line the
/// terminal wrapped reads as the sentence it is.
fn flowing_stderr(run: &CliRun) -> String {
    run.stderr.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// §FS-rhei-note.5 §FS-rhei-note.5.1: an arm's restate and its strike spend the
/// arm's own slot, so each line says `this arm's` and never `this task's`; the
/// task's own entry, which neither call replaced, is still composed.
#[test]
fn an_arms_restate_and_strike_say_the_slot_was_the_arms() {
    let (_dir, root) = note_fixture("note-arm-owner", None);
    for args in [&["--arm", "mock-alpha", ALPHA][..], &["--arm", "mock-beta", BETA], &[OWN]] {
        assert_success(&run_note(&root, &root, Some("auth.2"), args));
    }

    let restate = run_note(
        &root,
        &root,
        Some("auth.2"),
        &["--arm", "mock-alpha", "--restate", "auth.2@mock-beta"],
    );
    assert_success(&restate);
    assert_eq!(
        restate.stdout,
        "restated auth.2@mock-beta \u{2014} now the newest entry, and this arm's slot is spent; \
         replacing this arm's earlier entry\n"
    );
    let strike = run_note(
        &root,
        &root,
        Some("auth.2"),
        &["--arm", "mock-alpha", "--strike", "auth.2@mock-alpha"],
    );
    assert_success(&strike);
    assert_eq!(
        strike.stdout,
        "struck auth.2@mock-alpha \u{2014} out of composition; its bytes stay in \
         runtime/notes.md; replacing this arm's restate of auth.2@mock-beta\n"
    );
    for said in [&restate.stdout, &strike.stdout] {
        assert!(!said.contains("this task's"), "an arm spent its own slot, not its task's: {said}");
    }

    let block = next_ticket_notes(&root);
    assert!(
        block.contains(&format!("- [auth.2] {OWN}\n"))
            && block.contains(&format!("- [auth.2@mock-beta] {BETA}\n"))
            && !block.contains(ALPHA),
        "the task's own entry and beta's stay; alpha's slot holds its strike; got:\n{block}"
    );
}

/// §FS-rhei-note.4: a duplicate's help offers the restate that endorses the
/// matched entry. An arm's entry is named by its token, and an arm calling is
/// shown its whole command with `--task` and `--arm` kept; a task matching a
/// task's entry keeps the help it had before arms.
#[test]
fn a_duplicates_help_names_the_entry_and_keeps_the_arm() {
    let (_dir, root) = note_fixture("note-arm-duplicate-help", None);
    assert_success(&run_note(&root, &root, Some("auth.2"), &["--arm", "mock-alpha", ALPHA]));
    assert_success(&run_note(&root, &root, Some("auth.2"), &[OWN]));
    let written = store(&root);

    // (writing task, call, the restate its help offers)
    let cases: [(&str, &[&str], &str); 4] = [
        (
            "auth.2",
            &["--arm", "mock-beta", ALPHA],
            "rhei note --task auth.2 --arm mock-beta --restate auth.2@mock-alpha.",
        ),
        (
            "auth.2",
            &["--arm", "mock-beta", OWN],
            "rhei note --task auth.2 --arm mock-beta --restate auth.2.",
        ),
        ("billing.1", &[ALPHA], "rhei note --restate auth.2@mock-alpha."),
        ("billing.1", &[OWN], "rhei note --restate <task-id>."),
    ];
    for (task, args, hint) in cases {
        let run = run_note(&root, &root, Some(task), args);
        assert_eq!(run.status.code(), Some(1), "{args:?} is a duplicate; got:\n{}", run.stderr);
        let help = format!("endorse it instead, which costs you the same slot: {hint}");
        assert!(
            flowing_stderr(&run).contains(&help),
            "{args:?}: want {help:?}; got:\n{}",
            run.stderr
        );
        assert_eq!(store(&root), written, "{args:?} must write nothing");
    }
}

/// §FS-rhei-note.1 §FS-rhei-note.5.2: a `--strike` or `--restate` target the
/// record's bracket cannot carry back is usage, exit 2, naming the flag, with
/// nothing written. A well-formed target the plan cannot place is still carried.
#[test]
fn an_entry_target_the_record_cannot_carry_is_usage() {
    let (_dir, root) = note_fixture("note-arm-target-shape", None);
    assert_success(&run_note(&root, &root, Some("auth.2"), &[OWN]));
    let written = store(&root);

    for flag in ["--strike", "--restate"] {
        for bad in ["auth.1@a]b", "a b", "auth.1@mock alpha", "a]b", "", "@mock-alpha", "auth.1@"] {
            let run = run_note(&root, &root, Some("reporting.1"), &[flag, bad]);
            assert_eq!(run.status.code(), Some(2), "{flag} {bad:?} is usage; got:\n{}", run.stderr);
            assert_stderr_contains(&run, flag);
            assert_eq!(store(&root), written, "{flag} {bad:?} must write nothing");
        }
    }

    let unplaced = run_note(&root, &root, Some("reporting.1"), &["--strike", "nowhere.9@mock-x"]);
    assert_success(&unplaced);
    assert_eq!(store(&root), format!("{written}- [reporting.1 strikes nowhere.9@mock-x]\n"));
}
