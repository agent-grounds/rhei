//! A plan rewrite keeps the file's own permissions (`agent-grounds/rhei#860`).
//!
//! Every verb below replaces the plan through a temp file, which is created
//! private to its owner. Before the fix each one left a `644` plan at `600`,
//! and an executable bit was lost the same way.

// §FS-rhei-transition-cmd.3.6

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use super::*;

/// Readable by others, writable by the group, and executable: each a plan of its own.
const MODES: [u32; 3] = [0o644, 0o664, 0o755];

fn mode_of(path: &Path) -> u32 {
    fs::metadata(path).expect("plan metadata").permissions().mode() & 0o7777
}

fn plan_at(prefix: &str, mode: u32) -> (TestDir, std::path::PathBuf, std::path::PathBuf) {
    let (dir, plan, machine) = setup_single_file(prefix, INDEPENDENT_PLAN);
    fs::set_permissions(&plan, fs::Permissions::from_mode(mode)).expect("set the plan's mode");
    (dir, plan, machine)
}

fn assert_mode_kept(plan: &Path, mode: u32, verb: &str) {
    assert_eq!(
        mode_of(plan),
        mode,
        "{verb} must leave the plan at {mode:o}, the mode it had, not a temp file's private one"
    );
}

/// The `**State:**` rewrite of step 13, which every transition makes.
#[test]
fn issue_860_a_transition_keeps_the_plan_files_own_mode() {
    for mode in MODES {
        let (_dir, plan, machine) = plan_at("mode-transition", mode);

        assert_success(&run_transition(&plan, &machine, "1", "draft", "pending"));
        assert_mode_kept(&plan, mode, "rhei transition");
        assert_task_state(&plan, &machine, "1", "pending");
    }
}

/// The second rewrite of a terminal entry, which links the result, keeps the
/// mode as well, whether `rhei complete` or `rhei transition --result` made it.
#[test]
fn issue_860_terminal_finalization_keeps_the_plan_files_own_mode() {
    for mode in MODES {
        let (_dir, plan, machine) = setup_single_file("mode-terminal", INDEPENDENT_PLAN);
        assert_success(&run_transition(&plan, &machine, "1", "draft", "pending"));
        assert_success(&run_transition(&plan, &machine, "2", "draft", "pending"));
        // Set only now, so what is measured is the terminal rewrites alone.
        fs::set_permissions(&plan, fs::Permissions::from_mode(mode)).expect("set the plan's mode");

        assert_success(&run_cli("complete", &plan, &machine, &["--task", "1", "--result", "done"]));
        assert_mode_kept(&plan, mode, "rhei complete");
        assert_success(&run_transition_with_result(
            &plan,
            &machine,
            "2",
            "pending",
            "completed",
            "done",
        ));
        assert_mode_kept(&plan, mode, "rhei transition --result into a final state");
        assert_task_state(&plan, &machine, "1", "completed");
        assert_task_state(&plan, &machine, "2", "completed");
    }
}

/// The `**Assignee:**` a claim writes replaces the plan the same way.
#[test]
fn issue_860_a_next_claim_keeps_the_plan_files_own_mode() {
    for mode in MODES {
        let (_dir, plan, machine) = plan_at("mode-claim", mode);

        assert_success(&run_cli("next", &plan, &machine, &["--no-callbacks", "--json"]));
        assert_mode_kept(&plan, mode, "rhei next");
        assert!(
            fs::read_to_string(&plan).expect("read the plan").contains("**Assignee:**"),
            "the claim must have rewritten the plan"
        );
    }
}

/// A task file of a directory workspace is the file a transition replaces, and
/// it keeps its own mode, not the index's.
#[test]
fn issue_860_a_transition_keeps_a_task_files_own_mode() {
    let index = "# Rhei: Workspace\n";
    let task = "### Task 1: Alpha\n**State:** draft\n";
    let (_dir, workspace, machine) =
        create_workspace("mode-task-file", index, &[("01-alpha.md", task)]);
    let task_file = workspace.join("tasks").join("01-alpha.md");
    fs::set_permissions(&task_file, fs::Permissions::from_mode(0o664)).expect("set the mode");

    assert_success(&run_transition(&workspace, &machine, "1", "draft", "pending"));
    assert_mode_kept(&task_file, 0o664, "rhei transition on a task file");
    assert!(
        fs::read_to_string(&task_file).expect("read the task file").contains("**State:** pending"),
        "the transition must have rewritten the task file"
    );
}
