//! After `rhei init` and a commit, the lock files rhei keeps beside what it
//! writes never show up untracked, and the rules that hide them hide no
//! authored file. §FS-rhei-init.3 §FS-rhei-init.3.1
//!
//! The first two cases run agent-grounds/rhei#894's own sequence — init, commit,
//! then `new`, `next`, `complete`, `note` and a `run` with nothing left to do —
//! in each init mode. The rule-set cases reach the lock files that sequence
//! does not write, such as a nested execution root's `.rhei/` and the spawn
//! locks, by laying them as empty files and asking `git check-ignore`.

use std::fs;

use super::init_lock_ignore_support::{
    assert_rule_set, is_lock_or_rhei_state, Scratch, AUTHORED, GENERATED_OUTPUT, LOCK_RULES,
    NESTED_LOCKS, ROOT_LOCKS,
};

/// The five lock files the ticket's sequence writes: the plan and journal
/// sidecars, and `.rhei/run.lock`. §FS-rhei-init.3.1
const SEQUENCE_LOCKS: [&str; 5] = [
    "index.panta.md.lock",
    "web.rhei.md.lock",
    "runtime.state-transitions.log.lock",
    "runtime.notes.md.lock",
    ".rhei/run.lock",
];

/// The ticket's writes after init, from `cwd`: a ticket in `web`, claimed,
/// completed, noted, and a run that finds nothing to advance, so no agent runs.
fn write_after_init(scratch: &Scratch, cwd: &std::path::Path) {
    scratch.rhei(cwd, &["new", "B", "--under", "web"]);
    scratch.rhei(cwd, &["next"]);
    scratch.rhei(cwd, &["complete", "--result", "done", "web.1"]);
    scratch.rhei(cwd, &["note", "--task", "web.1", "a fact for the next ticket"]);
    scratch.rhei(cwd, &["run", "web.rhei.md", "--no-tui"]);
}

/// `rhei init` without `--here`, then the user versions their plans by deleting
/// the host's `panta/` entry. §FS-rhei-init.3
fn init_default_and_unignore_panta(scratch: &Scratch) {
    scratch.rhei(&scratch.repo, &["init"]);
    let host = scratch.ignore_lines("");
    assert!(host.iter().any(|line| line == "panta/"), "premise: init ignores panta/ at the host");
    let kept: Vec<&str> =
        host.iter().map(String::as_str).filter(|line| line.trim() != "panta/").collect();
    fs::write(scratch.repo.join(".gitignore"), kept.join("\n") + "\n")
        .expect("the host .gitignore is rewritten");
}

fn premise_written(scratch: &Scratch, paths: &[String]) {
    for path in paths {
        assert!(scratch.repo.join(path).is_file(), "premise: the sequence writes {path}");
    }
}

fn assert_no_lock_untracked(scratch: &Scratch, after: &str) {
    let untracked = scratch.untracked();
    let locks: Vec<&String> = untracked.iter().filter(|path| is_lock_or_rhei_state(path)).collect();
    assert!(
        locks.is_empty(),
        "after {after}, rhei's lock files are untracked, so `git add -A` commits them: {locks:?}\n\
         `git status --porcelain --untracked-files=all`:\n{}",
        scratch.porcelain()
    );
}

/// The sequence #894 reports, with `--here`: no path is left untracked, so the
/// only change in `git status` is the plan the sequence edited.
/// §FS-rhei-init.3 §FS-rhei-init.3.1
#[test]
#[ignore = "red until #894: after `rhei init --here` and a commit, `rhei new`/`complete`/`note`/`run` \
            leave the plan and journal sidecars and .rhei/run.lock untracked; implement removes this"]
fn init_here_then_writes_leave_no_lock_file_untracked() {
    let scratch = Scratch::new("init-lock-here-sequence");
    let repo = scratch.repo.clone();
    fs::write(repo.join("web.rhei.md"), "# Rhei: Web\n\n## Tasks\n").expect("the plan is written");
    scratch.rhei(&repo, &["init", "--here"]);
    scratch.commit_all("rhei init --here");

    write_after_init(&scratch, &repo);

    premise_written(&scratch, &SEQUENCE_LOCKS.map(String::from));
    assert_no_lock_untracked(&scratch, "`rhei init --here` and a commit");
    let untracked = scratch.untracked();
    assert!(
        untracked.is_empty(),
        "nothing the sequence wrote is left untracked: {untracked:?}\n{}",
        scratch.porcelain()
    );
}

/// The same sequence in default mode, once the user has deleted the host's
/// `panta/` entry to version their plans: the project's own `.gitignore` keeps
/// every lock file out. §FS-rhei-init.3 §FS-rhei-init.3.1
#[test]
#[ignore = "red until #894: in default mode with panta/ un-ignored at the host, `rhei new`/`complete`/\
            `note`/`run` leave panta/'s sidecars and panta/.rhei/run.lock untracked; implement removes this"]
fn init_default_then_writes_leave_no_lock_file_untracked_under_panta() {
    let scratch = Scratch::new("init-lock-default-sequence");
    init_default_and_unignore_panta(&scratch);
    scratch.commit_all("version the plans");

    let panta = scratch.repo.join("panta");
    scratch.rhei(&panta, &["new", "Web"]);
    write_after_init(&scratch, &panta);

    premise_written(&scratch, &SEQUENCE_LOCKS.map(|path| format!("panta/{path}")));
    assert_no_lock_untracked(&scratch, "`rhei init`, un-ignoring panta/ and a commit");
}

/// With `--here`, the host's `.gitignore` ignores every lock file rhei keeps,
/// at the project root and in a nested workspace rhei's execution root, and no
/// authored file. §FS-rhei-init.3.1
#[test]
#[ignore = "red until #894: `rhei init --here` seeds no rule for the plan and journal sidecars or \
            the locks in .rhei/, at the root or in a nested execution root; implement removes this"]
fn init_here_rules_ignore_every_lock_and_no_authored_file() {
    let scratch = Scratch::new("init-lock-here-rules");
    scratch.rhei(&scratch.repo, &["init", "--here"]);

    let locks: Vec<String> =
        ROOT_LOCKS.iter().chain(&NESTED_LOCKS).map(|p| p.to_string()).collect();
    let authored: Vec<String> = AUTHORED.iter().map(|p| p.to_string()).collect();
    assert_rule_set(&scratch, &locks, &authored);
}

/// In default mode, `panta/.gitignore` does the same for the project under
/// `panta/` once the host's `panta/` entry is gone. §FS-rhei-init.3.1
#[test]
#[ignore = "red until #894: `rhei init` seeds panta/.gitignore with no rule for the plan and journal \
            sidecars or the locks in .rhei/; implement removes this"]
fn init_default_rules_ignore_every_lock_and_no_authored_file_under_panta() {
    let scratch = Scratch::new("init-lock-default-rules");
    init_default_and_unignore_panta(&scratch);

    let under = |p: &&str| format!("panta/{p}");
    let locks: Vec<String> = ROOT_LOCKS.iter().chain(&NESTED_LOCKS).map(under).collect();
    let authored: Vec<String> = AUTHORED.iter().map(under).collect();
    assert_rule_set(&scratch, &locks, &authored);
}

/// Over a hand-maintained `.gitignore` that already holds some entries, init
/// appends each missing one once and rewrites nothing, and a forced re-init
/// appends nothing more. §FS-rhei-init.3
#[test]
#[ignore = "red until #894: `rhei init --here` appends none of the four lock rules; implement removes this"]
fn init_here_appends_each_seeded_entry_once_after_existing_lines() {
    let scratch = Scratch::new("init-lock-append-once");
    let original = ["target/", "runtime/", "*.md.lock"];
    fs::write(scratch.repo.join(".gitignore"), original.join("\n") + "\n")
        .expect("the hand-maintained .gitignore is written");

    scratch.rhei(&scratch.repo, &["init", "--here"]);
    assert_seeded_once(&scratch, &original, "`rhei init --here`");
    scratch.rhei(&scratch.repo, &["init", "--here", "--force"]);
    assert_seeded_once(&scratch, &original, "a second, forced `rhei init --here`");
}

fn assert_seeded_once(scratch: &Scratch, original: &[&str], after: &str) {
    let lines = scratch.ignore_lines("");
    let text = lines.join("\n");
    assert!(
        lines.len() >= original.len() && lines[..original.len()] == *original,
        "after {after}, the lines already there come first, unchanged and in order:\n{text}"
    );
    let wrong: Vec<(&str, usize)> = GENERATED_OUTPUT
        .iter()
        .chain(&LOCK_RULES)
        .map(|entry| (*entry, lines.iter().filter(|line| line.trim() == *entry).count()))
        .filter(|(_, count)| *count != 1)
        .collect();
    assert!(
        wrong.is_empty(),
        "after {after}, every seeded entry appears exactly once; these do not, as (entry, count): \
         {wrong:?}\n.gitignore:\n{text}"
    );
}
