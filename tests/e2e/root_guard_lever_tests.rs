//! A degraded root guard names `XDG_STATE_HOME` as its lever, and that variable
//! also moves the project's budget witness, so the warning says to set it for
//! every rhei call on the project rather than for one. §FS-rhei-recover.4.1
//!
//! The reported case: a sandbox made the account's state directory read-only, a
//! nested `rhei transition` printed the warning, the agent redirected
//! `XDG_STATE_HOME` for that call alone, and the witness forked so the next
//! `rhei run` refused the journal as untrustworthy (agent-grounds/rhei#797).

use std::fs;
use std::path::Path;

use super::*;

/// What the lever must say beside the variable it names. §FS-rhei-recover.4.1
fn assert_warning_names_the_witness(stderr: &str) {
    let warning = stderr
        .lines()
        .find(|line| line.starts_with("warning: cannot create root guard lock"))
        .unwrap_or_else(|| panic!("a degraded guard warns:\n{stderr}"));
    for phrase in ["XDG_STATE_HOME", "budget witness", "every rhei call on this project"] {
        assert!(warning.contains(phrase), "the warning should say {phrase:?}:\n{warning}");
    }
}

/// `rhei transition` with `XDG_STATE_HOME` at `state`, a value or none.
fn transition(dir: &Path, plan: &Path, machine: &Path, state: Option<&Path>) -> String {
    let home = dir.join(".home");
    fs::create_dir_all(&home).unwrap();
    let mut cmd = rhei_process();
    match state {
        Some(state) => cmd.env("HOME", &home).env("XDG_STATE_HOME", state),
        None => cmd.env_remove("HOME").env_remove("XDG_STATE_HOME"),
    };
    let out = cmd
        .arg("--state-machine")
        .arg(machine)
        .args(["transition"])
        .arg(plan)
        .args(["--task", "1", "--from", "draft", "--to", "pending", "--no-callbacks"])
        .output()
        .expect("rhei transition runs");
    stderr(&out)
}

/// An account state directory that cannot be written: its parent is a regular
/// file, which is the failure on every platform. §FS-rhei-recover.4.1
#[test]
#[ignore = "red until #797: the warning names the budget witness and every call; implement removes this"]
fn unwritable_state_directory_warning_says_the_lever_also_moves_the_budget_witness() {
    let (dir, plan, machine) = setup_single_file("root-guard-lever", LINEAR_PLAN);
    let blocker = dir.join("not-a-directory");
    fs::write(&blocker, b"").unwrap();
    let stderr = transition(&dir, &plan, &machine, Some(&blocker.join("state")));
    assert_warning_names_the_witness(&stderr);
}

/// No account state directory can be located at all: the same lever, the same
/// warning about what else it moves. §FS-rhei-recover.4.1
#[cfg(unix)]
#[test]
#[ignore = "red until #797: the warning names the budget witness and every call; implement removes this"]
fn unlocatable_state_directory_warning_says_the_lever_also_moves_the_budget_witness() {
    let (dir, plan, machine) = setup_single_file("root-guard-lever-none", LINEAR_PLAN);
    let stderr = transition(&dir, &plan, &machine, None);
    assert!(stderr.contains("cannot locate rhei platform state directory"), "{stderr}");
    assert_warning_names_the_witness(&stderr);
}
