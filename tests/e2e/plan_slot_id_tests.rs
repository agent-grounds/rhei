// An id given where a command takes a plan or project. The refusal is shared by
// every plan-taking subcommand, so its remedy must be one *this* subcommand
// accepts for what the token *is*: `--rhei <id>` or the rhei's path for a rhei
// id, `--task <id>` only for a ticket id on a subcommand that has `--task` (#778).

// §FS-rhei-errors.1.2.1.1

use std::path::{Path, PathBuf};

use super::new_tests::flattened_output;
use super::*;

/// The issue's project: a file rhei `csa-profile` with ticket `1`, and a
/// directory rhei `csa-constants` with ticket `fold`. Returns the temp dir (to
/// keep it alive), the project root, and the `HOME` every spawn uses.
fn csa_project(prefix: &str) -> (TestDir, PathBuf, PathBuf) {
    let dir = unique_temp_dir(prefix);
    let project = dir.join("project");
    let constants_tasks = project.join("csa-constants").join("tasks");
    std::fs::create_dir_all(&constants_tasks).expect("the project should be creatable");
    write_fixture_file(&project, "index.panta.md", "# Panta: CSA streams\n");
    write_fixture_file(
        &project,
        "csa-profile.rhei.md",
        "# Rhei: CSA profile\n\n## Tasks\n\n### Task 1: Measure the CSA profile\n\
         **State:** pending\n",
    );
    write_fixture_file(&project.join("csa-constants"), "index.rhei.md", "# Rhei: CSA constants\n");
    write_fixture_file(
        &constants_tasks,
        "fold.md",
        "### Task fold: Fold the CSA constants\n**State:** pending\n",
    );
    let home = dir.join(".home");
    (dir, project, home)
}

/// Run `rhei <args>` from `cwd`, with no `--state-machine`: the reader in the
/// issue typed none, and the built-in machine resolves the same way for the
/// refusal and for every remedy it offers.
fn rhei_in(cwd: &Path, home: &Path, args: &[String]) -> CliRun {
    let mut cmd = rhei_command(home);
    cmd.current_dir(cwd).args(args);
    CliRun::from(&cmd.output().expect("rhei command should run"))
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// The refusal: it still refuses, with exit 1. §FS-rhei-errors.1.2.1.1
fn refused(cwd: &Path, home: &Path, line: &str) -> String {
    let result = rhei_in(cwd, home, &words(line));
    assert_eq!(
        result.status.code(),
        Some(1),
        "`rhei {line}` should still be refused with exit 1\nstdout:\n{}\nstderr:\n{}",
        result.stdout,
        result.stderr
    );
    flattened_output(&result)
}

/// Split one shell command line the way a POSIX shell or `cmd` would for the
/// quoting rhei prints: single and double quotes group, nothing else is special.
fn shell_words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    for c in line.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => current.push(c),
            None if c == '\'' || c == '"' => {
                quote = Some(c);
                started = true;
            }
            None if c.is_whitespace() => {
                if started {
                    out.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            None => {
                current.push(c);
                started = true;
            }
        }
    }
    if started {
        out.push(current);
    }
    out
}

/// Every backticked `rhei …` command the refusal offers.
fn offered_commands(said: &str) -> Vec<String> {
    said.split('`')
        .skip(1)
        .step_by(2)
        .filter(|span| span.starts_with("rhei "))
        .map(str::to_string)
        .collect()
}

/// Run every offered command, as printed, from the directory the refusal was
/// printed in, and require each to be accepted. §FS-rhei-errors.1.2
fn assert_offered_commands_run(cwd: &Path, home: &Path, refused_line: &str, said: &str) {
    assert_offered_commands_reach(cwd, home, refused_line, said, None);
}

/// [`assert_offered_commands_run`], where an offered command may also end with
/// exit 1 on `outcome`: the plan's own answer once the command took its target,
/// as `rhei run --dry-run` stops at a ticket only a person can advance.
fn assert_offered_commands_reach(
    cwd: &Path,
    home: &Path,
    refused_line: &str,
    said: &str,
    outcome: Option<&str>,
) {
    for command in offered_commands(said) {
        let argv = shell_words(&command);
        let result = rhei_in(cwd, home, &argv[1..]);
        let reached = outcome.is_some_and(|outcome| {
            result.status.code() == Some(1) && flattened_output(&result).contains(outcome)
        });
        assert!(
            result.status.success() || reached,
            "`rhei {refused_line}` offered `{command}`, which is refused as printed\n\
             refusal:\n{said}\nstdout:\n{}\nstderr:\n{}",
            result.stdout,
            result.stderr
        );
    }
}

/// The one offered command that starts with `rhei <subcommand>` and carries
/// `needle`, which the refusal must name.
fn assert_offers(said: &str, subcommand: &str, needle: &str, refused_line: &str) {
    let prefix = format!("rhei {subcommand}");
    assert!(
        offered_commands(said).iter().any(|c| c.starts_with(&prefix) && c.contains(needle)),
        "`rhei {refused_line}` should offer a `{prefix} … {needle}` command; got:\n{said}"
    );
}

/// A rhei id on a subcommand that has `--rhei` is offered `--rhei <id>`, never
/// `--task`, and the offer runs. §FS-rhei-errors.1.2.1.1
#[test]
fn a_rhei_id_is_offered_rhei_where_the_subcommand_has_it() {
    let (_dir, project, home) = csa_project("plan-slot-id-rhei");
    let line = "list csa-profile";
    let said = refused(&project, &home, line);
    assert!(!said.contains("--task"), "a rhei id is not a ticket; got:\n{said}");
    assert_offers(&said, "list", "--rhei csa-profile", line);
    assert_offered_commands_run(&project, &home, line, &said);
}

/// A rhei id on a subcommand with no `--rhei` is offered the rhei's path, as it
/// resolves from where the command ran, and the offer runs. §FS-rhei-errors.1.2.1.1
#[test]
fn a_rhei_id_is_offered_its_path_where_the_subcommand_has_no_rhei() {
    let (_dir, project, home) = csa_project("plan-slot-id-path");
    let constants = project.join("csa-constants");
    for (cwd, line) in [(&constants, "validate csa-constants"), (&project, "validate csa-profile")]
    {
        let said = refused(cwd, &home, line);
        assert!(!said.contains("--task"), "validate takes no `--task`; got:\n{said}");
        assert!(!said.contains("--rhei"), "validate takes no `--rhei`; got:\n{said}");
        assert_offers(&said, "validate", "", line);
        assert_offered_commands_run(cwd, &home, line, &said);
    }
}

/// A subcommand that takes `--task` still gets `--rhei` for a rhei id: a rhei is
/// not a ticket. §FS-rhei-errors.1.2.1.1
#[test]
fn a_rhei_id_is_offered_rhei_even_where_the_subcommand_takes_task() {
    let (_dir, project, home) = csa_project("plan-slot-id-cost-rhei");
    let line = "cost csa-profile";
    let said = refused(&project, &home, line);
    assert!(!said.contains("--task"), "a rhei id is not a ticket; got:\n{said}");
    assert_offers(&said, "cost", "--rhei csa-profile", line);
    assert_offered_commands_run(&project, &home, line, &said);
}

/// A ticket id on a subcommand that takes `--task` keeps `--task <id>`, named as
/// a command that runs from here. §FS-rhei-errors.1.2.1.1
#[test]
fn a_ticket_id_is_offered_task_where_the_subcommand_takes_it() {
    let (_dir, project, home) = csa_project("plan-slot-id-cost-task");
    for (subcommand, line) in
        [("cost", "cost csa-profile.1"), ("reset", "reset --dry-run csa-profile.1")]
    {
        let said = refused(&project, &home, line);
        assert_offers(&said, subcommand, "--task csa-profile.1", line);
        assert_offered_commands_run(&project, &home, line, &said);
    }
}

/// A ticket id on a subcommand with no `--task` is given the path form only.
/// §FS-rhei-errors.1.2.1.1
#[test]
fn a_ticket_id_names_no_task_where_the_subcommand_lacks_it() {
    let (_dir, project, home) = csa_project("plan-slot-id-ticket-no-task");
    for line in ["list csa-profile.1", "validate csa-profile.1"] {
        let said = refused(&project, &home, line);
        assert!(!said.contains("--task"), "`rhei {line}` takes no `--task`; got:\n{said}");
        assert_offered_commands_run(&project, &home, line, &said);
    }
}

/// Every subcommand that prints this refusal names only the flags it takes:
/// `--rhei <id>` where it has `--rhei`, and `--task` nowhere, because the token
/// is a rhei id; and every command it offers runs as printed, keeping what else
/// the subcommand was given. §FS-rhei-errors.1.2.1.1
#[test]
fn every_plan_slot_subcommand_names_only_flags_it_takes() {
    // (subcommand line, has `--rhei`, the plan's own exit-1 answer it may reach)
    // — `rhei <subcommand> --help` is the source. Each runs on a project of its
    // own, so what one offer changes (a seal, an allowance) is not another's input.
    let subcommands = [
        ("validate", false, None),
        ("render --format json", false, None),
        ("render --format github", false, None),
        ("states", true, None),
        ("roster", false, None),
        ("list --terminal", true, None),
        ("viz", false, None),
        ("summary", true, None),
        ("verify", false, Some("nothing to verify")),
        ("seal", true, None),
        ("run --dry-run", true, Some("manual-only")),
        ("next", true, None),
        ("reset --dry-run", true, None),
        ("cost", true, None),
        ("budget init --invocations 5 --reason 'a fixed allowance'", false, None),
        ("budget show", true, Some("no budget account yet")),
    ];
    let mut wrong = Vec::new();
    for (subcommand, has_rhei, outcome) in subcommands {
        let (_dir, project, home) = csa_project("plan-slot-id-sweep");
        let line = format!("{subcommand} csa-profile");
        let result = rhei_in(&project, &home, &shell_words(&line));
        let said = flattened_output(&result);
        if result.status.code() != Some(1) {
            wrong.push(format!("`rhei {line}` is not refused with exit 1: {said}"));
            continue;
        }
        if said.contains("--task") {
            wrong.push(format!("`rhei {line}` names `--task` for a rhei id: {said}"));
        }
        if has_rhei && !said.contains("--rhei csa-profile") {
            wrong.push(format!("`rhei {line}` does not name `--rhei csa-profile`: {said}"));
        }
        if !has_rhei && said.contains("--rhei") {
            wrong.push(format!("`rhei {line}` names `--rhei`, which it lacks: {said}"));
        }
        let given = subcommand.split_once(' ').map_or("", |(_, given)| given);
        let offered = offered_commands(&said);
        if offered.is_empty() {
            wrong.push(format!("`rhei {line}` offers no command: {said}"));
        }
        // Compared as words: the offer quotes for the platform's shell (`"…"` on Windows).
        let given_words = shell_words(given);
        let keeps_given = |command: &String| {
            let words = shell_words(command);
            given_words.is_empty() || words.windows(given_words.len()).any(|w| w == given_words)
        };
        if !offered.iter().all(keeps_given) {
            wrong.push(format!("`rhei {line}` drops `{given}` from its offer: {said}"));
        }
        assert_offered_commands_reach(&project, &home, &line, &said, outcome);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The user's own `--rhei` and `--task` survive into the offer beside the flag it
/// adds, so the offer reaches no more than the command as typed: a reset given
/// `--task` stays that ticket's closure. A ticket outside the user's own `--rhei`
/// meets that bound's refusal rather than losing it. §FS-rhei-errors.1.2.1.1
#[test]
fn a_given_rhei_or_task_survives_into_the_offer() {
    // (refused line, the user's flag that must survive, the flag the offer adds,
    // what the offered command must say, the plan's exit-1 answer it may reach)
    let cases = [
        (
            "reset --dry-run --task csa-profile.1 csa-profile",
            "--task csa-profile.1",
            "--rhei csa-profile",
            Some("narrowed to 1 ticket(s) that --task reaches"),
            None,
        ),
        (
            "run --dry-run --task csa-profile.1 csa-profile",
            "--task csa-profile.1",
            "--rhei csa-profile",
            Some("narrowed to 1 rhei: csa-profile"),
            Some("manual-only"),
        ),
        (
            "list --rhei csa-constants csa-profile",
            "--rhei csa-constants",
            "--rhei csa-profile",
            Some("csa-constants.fold"),
            None,
        ),
        (
            "reset --dry-run --rhei csa-constants csa-profile.1",
            "--rhei csa-constants",
            "--task csa-profile.1",
            None,
            Some("outside the --rhei scope (csa-constants)"),
        ),
    ];
    let mut wrong = Vec::new();
    for (line, kept, added, says, outcome) in cases {
        let (_dir, project, home) = csa_project("plan-slot-id-given-flags");
        let said = refused(&project, &home, line);
        let offered = offered_commands(&said);
        if offered.is_empty() || !offered.iter().all(|c| c.contains(kept) && c.contains(added)) {
            wrong.push(format!("`rhei {line}` should offer `{kept}` with `{added}`: {said}"));
            continue;
        }
        assert_offered_commands_reach(&project, &home, line, &said, outcome);
        if let Some(says) = says {
            for command in &offered {
                let result = rhei_in(&project, &home, &shell_words(command)[1..]);
                let output = flattened_output(&result);
                if !output.contains(says) {
                    wrong.push(format!("`{command}` should say `{says}`: {output}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
