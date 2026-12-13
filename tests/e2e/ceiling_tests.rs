//! A ceiling bounds every upward walk rhei makes. §FS-rhei-panta.6.8
//!
//! Each case builds what a walk would find inside its own directory, one level
//! above where its command runs, and runs the command twice: once as the
//! harness starts it, whose ceiling lies above the test's directory, so the walk
//! finds it; and once with a ceiling between the two, so it does not.

use std::fs;
use std::path::{Path, PathBuf};

use super::*;

const CEILING: &str = "RHEI_CEILING_DIRECTORIES";

/// `rhei` from `cwd`, with a home inside `dir`, under `ceiling` when given and
/// otherwise under the harness's own.
fn run_with(args: &[&str], cwd: &Path, dir: &Path, ceiling: Option<&Path>) -> CliRun {
    let mut cmd = rhei_command(dir.join("home"));
    if let Some(ceiling) = ceiling {
        cmd.env(CEILING, ceiling);
    }
    CliRun::from(&cmd.current_dir(cwd).args(args).output().expect("rhei should run"))
}

/// `outer`, which holds a Panta project as its conventional `panta/` child, and
/// `outer/work`, where the commands run.
fn project_above(dir: &Path) -> (PathBuf, PathBuf) {
    let outer = dir.join("outer");
    let work = outer.join("work");
    fs::create_dir_all(&work).expect("create the working directory");
    assert_success(&run_with(&["init"], &outer, dir, None));
    assert!(outer.join("panta/index.panta.md").is_file(), "`rhei init` lays outer/panta");
    (outer, work)
}

/// The built-in `fix` template, by path: it needs no values.
fn fix_template() -> String {
    repo_root().join("crates/rhei-cli/templates/fix").to_str().unwrap().to_owned()
}

fn one_line(text: &str) -> String {
    text.replace(['│', '\n'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The omitted target's walk, by the `panta/` child rule, stops below the
/// ceiling, and then says what it says at the filesystem root.
/// §FS-rhei-panta.6.8 §FS-rhei-panta.6
#[test]
fn an_omitted_target_never_resolves_to_a_project_at_or_above_the_ceiling() {
    let dir = unique_temp_dir("ceiling-omitted-target");
    let (outer, work) = project_above(&dir);

    assert_success(&run_with(&["list"], &work, &dir, None));
    let bounded = run_with(&["list"], &work, &dir, Some(&outer));
    assert!(
        !bounded.status.success(),
        "the project above the ceiling resolved:\n{}",
        bounded.stdout
    );
    assert!(
        one_line(&bounded.stderr).contains("no Rhei plan found"),
        "the refusal says nothing was found:\n{}",
        bounded.stderr
    );
}

/// The directory a walk starts from is examined even when it is listed.
/// §FS-rhei-panta.6.8
#[test]
fn the_starting_directory_is_examined_even_when_it_is_the_ceiling() {
    let dir = unique_temp_dir("ceiling-start");
    let (outer, _) = project_above(&dir);
    let project = outer.join("panta");

    assert_success(&run_with(&["list"], &project, &dir, Some(&project)));
}

/// `rhei instantiate`'s default output joins the project the walk finds, and a
/// project above the ceiling is outside: the output lands beside the command.
/// §FS-rhei-panta.6.8 §FS-rhei-templates.6.2
#[test]
fn the_default_output_never_joins_a_project_above_the_ceiling() {
    let dir = unique_temp_dir("ceiling-default-output");
    let (outer, work) = project_above(&dir);
    let template = fix_template();

    let bounded = run_with(&["instantiate", &template], &work, &dir, Some(&outer));
    assert_success(&bounded);
    assert!(work.join("fix").is_dir(), "the output lands in ./fix:\n{}", bounded.stdout);
    assert!(!outer.join("panta/fix").exists(), "nothing lands in the project above the ceiling");

    fs::remove_dir_all(work.join("fix")).expect("clear the bounded output");
    assert_success(&run_with(&["instantiate", &template], &work, &dir, None));
    assert!(outer.join("panta/fix").is_dir(), "without the ceiling the project is joined");
    assert!(!work.join("fix").exists(), "and nothing lands beside the command");
}

/// An ancestor rhei home at or above the ceiling is not a template root.
/// §FS-rhei-panta.6.8 §FS-rhei-templates.1.2
#[test]
fn template_homes_at_or_above_the_ceiling_are_not_searched() {
    let dir = unique_temp_dir("ceiling-template-home");
    let outer = dir.join("outer");
    let work = outer.join("work");
    let template = outer.join(".agent-grounds/rhei/templates/above-the-ceiling");
    fs::create_dir_all(&work).expect("create the working directory");
    fs::create_dir_all(&template).expect("create the template directory");
    write_fixture_file(
        &template,
        "template.yaml",
        "name: above-the-ceiling\nversion: 1.0.0\ndescription: Found by the walk\ninputs: []\n",
    );
    write_fixture_file(
        &template,
        "plan.rhei.md",
        "# Rhei: Above\n\n## Tasks\n\n### Task 1: Work\n**State:** pending\n",
    );

    let found = run_with(&["templates", "--source", "project"], &work, &dir, None);
    assert!(found.stdout.contains("above-the-ceiling"), "control:\n{}", found.stdout);
    let bounded = run_with(&["templates", "--source", "project"], &work, &dir, Some(&outer));
    assert!(!bounded.stdout.contains("above-the-ceiling"), "bounded:\n{}", bounded.stdout);
}

/// Every `git` rhei starts receives the ceiling: a repository above it is no
/// repository, so a standalone output gets no versioning note.
/// §FS-rhei-panta.6.8 §FS-rhei-templates.6.2
#[test]
fn git_finds_no_repository_above_the_ceiling() {
    let dir = unique_temp_dir("ceiling-git");
    let outer = dir.join("outer");
    let work = outer.join("work");
    fs::create_dir_all(&work).expect("create the working directory");
    if !git_init_or_absent(&outer) {
        return;
    }
    let template = fix_template();
    let note = "inside a git repository and is not gitignored";

    let bounded = run_with(&["instantiate", &template], &work, &dir, Some(&outer));
    assert_success(&bounded);
    assert!(!one_line(&bounded.stdout).contains(note), "bounded:\n{}", bounded.stdout);

    fs::remove_dir_all(work.join("fix")).expect("clear the bounded output");
    let found = run_with(&["instantiate", &template], &work, &dir, None);
    assert_success(&found);
    assert!(one_line(&found.stdout).contains(note), "control:\n{}", found.stdout);
}

/// `rhei init` neither warns about an enclosing project nor hints at an
/// enclosing repository at or above the ceiling. §FS-rhei-panta.6.8
/// §FS-rhei-init.2 §FS-rhei-init.4
#[test]
fn init_sees_no_enclosing_project_or_repository_above_the_ceiling() {
    let dir = unique_temp_dir("ceiling-init");
    let outer = dir.join("outer");
    let mid = outer.join("mid");
    fs::create_dir_all(outer.join(".git")).expect("mark the repository root");
    fs::create_dir_all(&mid).expect("create the enclosing project's host");
    assert_success(&run_with(&["init", "--here"], &mid, &dir, None));
    let warning = "is inside the Panta project at";
    let hint = "enclosing repository root";

    let host = mid.join("bounded");
    fs::create_dir_all(&host).expect("create the bounded host");
    let bounded = run_with(&["init"], &host, &dir, Some(&mid));
    assert_success(&bounded);
    let bounded = one_line(&format!("{}{}", bounded.stdout, bounded.stderr));
    assert!(!bounded.contains(warning) && !bounded.contains(hint), "bounded:\n{bounded}");

    let host = mid.join("found");
    fs::create_dir_all(&host).expect("create the control host");
    let found = run_with(&["init"], &host, &dir, None);
    assert_success(&found);
    let found = one_line(&format!("{}{}", found.stdout, found.stderr));
    assert!(found.contains(warning) && found.contains(hint), "control:\n{found}");
}
