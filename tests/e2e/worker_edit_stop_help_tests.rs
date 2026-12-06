//! The `help:` of an attributed stop follows the line that broke: a break under
//! no task's heading gets the loader's help, and a plain break in the text under
//! a task's heading keeps the help about what a task body may hold (#522).
//! A precise parser remedy survives either attribution. §FS-rhei-errors.1.2
//!
//! Every case here is a plan broken before the run starts, so no worker runs:
//! the startup load is attributed the way a mid-run reload is, and where the
//! parser kind and line distinguish the appropriate help.
// §FS-rhei-run.3.7.6

use std::fs;
use std::path::{Path, PathBuf};

use super::*;

/// The sentence of the help about a task body's text.
const HEADING_HELP: &str = "a heading inside a task body declares a child task";

/// The head of the loader's plan-authoring help.
const PLAN_AUTHORING_HELP: &str = "check the plan's task metadata (**State:**";

/// A directory plan named `name`, with `index` as its `index.rhei.md` and each
/// of `tasks` under `tasks/`.
fn directory_plan(dir: &TestDir, name: &str, index: &str, tasks: &[(&str, &str)]) -> PathBuf {
    let plan = dir.join(name);
    fs::create_dir_all(plan.join("tasks")).expect("create the plan's directories");
    fs::write(plan.join("index.rhei.md"), index).expect("write the index");
    for (file, text) in tasks {
        fs::write(plan.join("tasks").join(file), text).expect("write a task file");
    }
    plan
}

/// `rhei <args> <plan>` with its state under `dir`, read with miette's wrap
/// undone and Windows path separators read as `/`, the way the cases name them.
fn rhei(dir: &TestDir, args: &[&str], plan: &Path) -> CliRun {
    // Run from the resolved directory, so Windows short names and macOS's /private/var
    // alias cannot keep the child's cwd from prefixing the resolved plan path.
    let cwd = rhei_core::platform::canonical_path(dir).expect("the test directory should resolve");
    let out = rhei_command(dir.join(".home"))
        .current_dir(cwd)
        .args(args)
        .arg(plan)
        .output()
        .expect("rhei should run");
    let mut run = CliRun::from(&out);
    run.stderr = run.stderr.replace('\\', "/");
    run
}

/// What a run on `plan` prints, in the order a reader meets it.
fn run_once(dir: &TestDir, plan: &Path) -> CliRun {
    let run = rhei(dir, &["run", "--no-tui", "--no-dashboard"], plan);
    assert!(!run.status.success(), "the plan is broken, so the run refuses\n{}", run.stderr);
    run
}

/// The diagnostic's `help:` footer, as one line.
fn help_of(run: &CliRun) -> String {
    run.stderr
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("help:"))
        .map(|help| help.trim().to_string())
        .unwrap_or_else(|| panic!("the diagnostic carries a help line:\n{}", run.stderr))
}

/// A plan broken under no task's heading stops `rhei run` with the head it has
/// today, naming no task, and a help that contains `loader_help`.
fn assert_run_gives_loader_help(
    dir: &TestDir,
    plan: &Path,
    head: &str,
    message: &str,
    loader_help: &str,
) -> CliRun {
    let run = run_once(dir, plan);
    assert!(run.stderr.contains(head), "the head names the line: `{head}`\n{}", run.stderr);
    assert!(run.stderr.contains(message), "the head carries the loader's message\n{}", run.stderr);
    assert!(!run.stderr.contains("'s text broke the plan"), "no task holds it\n{}", run.stderr);
    let help = help_of(&run);
    assert!(
        !help.contains(HEADING_HELP),
        "no task body holds the break, so the help must not send the reader to one: {help}"
    );
    assert!(help.contains(loader_help), "the help is the loader's (`{loader_help}`): {help}");
    run
}

/// A header line of the index: there `rhei validate` gives the same parse
/// error the same plan-authoring help, so the run's help is compared with it.
fn assert_loader_help(dir: &TestDir, plan: &Path, head: &str, message: &str) {
    let validate = rhei(dir, &["validate"], plan);
    assert!(!validate.status.success(), "validate refuses it too\n{}", validate.stderr);
    let loader_help = help_of(&validate);
    assert!(loader_help.contains(PLAN_AUTHORING_HELP), "validate's parse help: {loader_help}");
    assert_run_gives_loader_help(dir, plan, head, message, &loader_help);
}

/// The report's first fixture: a retired `**States:**` header line, on line 2
/// of the index, above every task.
/// §FS-rhei-plan-language.2.2 §FS-rhei-errors.1.2
#[test]
fn a_retired_states_line_stops_the_run_with_the_loaders_help() {
    let dir = unique_temp_dir("stop-help-states-line");
    let index = "# Rhei: demo\n**States:** x\n\n### Task 1: One\n**State:** pending\n\nBody.\n";
    // Resolved like the child's cwd, so the source edit stays relative while the
    // retry keeps its absolute target.
    let plan =
        rhei_core::platform::canonical_path(&directory_plan(&dir, "states-line", index, &[]))
            .expect("the workspace path should resolve");
    let edit = "delete line 2 of states-line/index.rhei.md";
    let validate = rhei(&dir, &["validate"], &plan);
    assert!(!validate.status.success(), "validate refuses it too\n{}", validate.stderr);
    let validate_help = help_of(&validate);
    let target = rhei_core::platform::shell_quote(&plan.display().to_string()).replace('\\', "/");
    assert_eq!(validate_help, format!("{edit}, then re-run: rhei validate {target}"));
    assert!(!validate.stderr.contains(PLAN_AUTHORING_HELP), "{}", validate.stderr);
    assert!(!validate.stderr.contains("check the markdown structure"), "{}", validate.stderr);
    let run = assert_run_gives_loader_help(
        &dir,
        &plan,
        "the plan broke at index.rhei.md:2 (",
        "is no longer part of the plan language",
        edit,
    );
    assert_eq!(
        help_of(&run),
        format!("{edit}, then re-run: rhei run --no-tui --no-dashboard {target}")
    );
    assert!(!run.stderr.contains(PLAN_AUTHORING_HELP), "{}", run.stderr);
    assert!(!run.stderr.contains("check the markdown structure"), "{}", run.stderr);
}

/// The report's second fixture: a `## Tasks` section in a workspace index.
#[test]
fn a_tasks_section_in_the_index_stops_the_run_with_the_loaders_help() {
    let dir = unique_temp_dir("stop-help-tasks-section");
    let index = "# Rhei: demo\n\n## Tasks\n\n### Task 1: One\n**State:** pending\n\nBody.\n";
    let plan = directory_plan(&dir, "tasks-section", index, &[]);
    assert_loader_help(
        &dir,
        &plan,
        "the plan broke at index.rhei.md:3 (",
        "must not contain a '## Tasks' section",
    );
}

/// A task file's own heading on its first line, repeating another file's id, is
/// not text under any task's heading, though Task 2's region holds it: the run
/// names no task and gives the loader's help, which fits a rewritten heading.
/// `rhei validate`'s workspace check says more here (renumber one), so the help
/// is not compared with validate's.
#[test]
fn a_task_files_own_heading_line_stops_the_run_with_the_loaders_help() {
    let dir = unique_temp_dir("stop-help-heading-line");
    let one = "### Task 1: One\n**State:** pending\n\nBody.\n";
    let two = "### Task 1: Two\n**State:** pending\n\nBody.\n";
    let plan = directory_plan(
        &dir,
        "heading-line",
        "# Rhei: demo\n",
        &[("01-one.md", one), ("02-two.md", two)],
    );
    assert_run_gives_loader_help(
        &dir,
        &plan,
        "the plan broke at tasks/02-two.md:1 (",
        "duplicate task ID '1'",
        PLAN_AUTHORING_HELP,
    );
}

/// The boundary: a heading inside a task body, there before the run started, is
/// text under that task's heading, so it keeps the help about task bodies.
#[test]
fn a_heading_in_a_task_body_before_the_run_keeps_the_heading_help() {
    let dir = unique_temp_dir("stop-help-heading-body");
    let task = "### Task 1: One\n**State:** pending\n\nBody.\n\n#### Notes\n\nMore.\n";
    let plan = directory_plan(&dir, "heading-body", "# Rhei: demo\n", &[("01-one.md", task)]);

    let run = run_once(&dir, &plan);
    assert!(
        run.stderr.contains("Task heading-body.1's text broke the plan at tasks/01-one.md:6"),
        "the break is attributed to the task whose region holds it\n{}",
        run.stderr
    );
    let help = help_of(&run);
    assert!(help.contains(HEADING_HELP), "the help is about the task body's text: {help}");
    assert!(!help.contains("**State:**, **Prior:**"), "not about task metadata: {help}");
}

/// A child task's heading in a task file, not on its first line, is not under
/// the child's own heading but under the task heading above it: a malformed one
/// names that task and keeps the help about task bodies.
#[test]
fn a_malformed_child_heading_in_a_task_file_keeps_the_heading_help() {
    let dir = unique_temp_dir("stop-help-child-heading");
    let task = "### Task 1: One\n**State:** pending\n\nBody.\n\n\
                #### Task 1.1 Child\n**State:** pending\n\nChild body.\n";
    let plan = directory_plan(&dir, "child-heading", "# Rhei: demo\n", &[("01-one.md", task)]);

    let run = run_once(&dir, &plan);
    assert!(
        run.stderr.contains("Task child-heading.1's text broke the plan at tasks/01-one.md:6 ("),
        "the break is attributed to the task heading above it\n{}",
        run.stderr
    );
    let help = help_of(&run);
    assert!(help.contains(HEADING_HELP), "the help is about the task body's text: {help}");
    assert!(!help.contains("**State:**, **Prior:**"), "not about task metadata: {help}");
}
