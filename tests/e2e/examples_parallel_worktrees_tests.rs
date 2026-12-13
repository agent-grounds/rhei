//! The parallel-worktrees example, the one example whose mock agent runs `git`
//! itself, with the repository the example's worktrees belong to.
//!
//! The rest of the examples share the harness in `examples_tests.rs`; what is
//! here is what only this one needs: a repository of its own and the proof that
//! its worktrees landed in it.

use std::fs;
use std::path::{Path, PathBuf};

use super::examples_tests::{copy_example_workspace, run_copied_example_with_mock_agents};
use super::*;

#[test]
fn example_parallel_worktrees_runs_with_mock_agents() {
    let (dir, workspace) =
        copy_example_workspace("example-parallel-worktrees", "examples/parallel-worktrees-example");
    if !give_example_its_own_repository(&dir) {
        eprintln!("skipping: git is not on this machine");
        return;
    }
    let (machine_path, result) = run_copied_example_with_mock_agents(
        &dir,
        &workspace,
        "states.yaml",
        &["--no-tui", "--parallel", "3"],
    );
    assert_success(&result);
    assert_all_tasks_in_state(&workspace, &machine_path, "completed");
    // The targets are subtasks of one `batch` ticket, so one tasks file keeps
    // --parallel; the batch reports once they finish. §FS-rhei-run.2.5
    assert!(workspace.join("runtime/report.md").exists(), "the batch ticket reports");
    // The integrate state's artifact is `summary`, not `result`: a declared
    // artifact called `result` would collide in the prompt and in stall reports
    // with the ticket's own terminal result. §FS-rhei-states.3.3
    for target in ["cli", "core", "validator"] {
        let summary = format!("parallel-worktrees-example.batch.{target}-summary.md");
        assert!(workspace.join("runtime/summaries").join(summary).exists(), "{target}");
    }
    // Each target got its own checkout, and every one belongs to the test's
    // repository: none is registered in a repository the test never named.
    // §REQ-test-isolation.4
    let own_repository = fs::canonicalize(&dir).expect("the test's directory resolves");
    for target in ["cli", "core", "validator"] {
        let worktree = workspace
            .join("runtime/worktrees")
            .join(format!("parallel-worktrees-example.batch.{target}"));
        assert!(worktree.is_dir(), "{target}: no worktree at {}", worktree.display());
        let common = git_common_dir(&worktree);
        assert!(
            common.starts_with(&own_repository),
            "{target}: the worktree belongs to {}, outside the test's own repository at {}",
            common.display(),
            own_repository.display()
        );
    }
}

/// Make `dir` a git repository with one commit, the repository a user runs the
/// parallel-worktrees example in; `false` when git is not on the machine.
///
/// The example adds its worktrees to whichever repository the checkout root
/// it is handed belongs to. Without one of its own the test lent it the
/// repository the suite runs in, and every run left three worktrees registered
/// in that checkout's `.git/worktrees`. So the fixture plants the repository
/// itself, in its own directory and above the workspace, as
/// §REQ-test-isolation.4 asks of a test exposed to a discovery the ceiling
/// does not bound.
fn give_example_its_own_repository(dir: &Path) -> bool {
    if !git_init_or_absent(dir) {
        return false;
    }
    // `git worktree add … HEAD` needs a commit to check out.
    let output = git_command()
        .current_dir(dir)
        .args(["-c", "user.name=Rhei Test", "-c", "user.email=rhei@example.test"])
        .args(["-c", "commit.gpgsign=false"])
        .args(["commit", "--allow-empty", "-q", "-m", "initial"])
        .output()
        .expect("git should start");
    assert!(
        output.status.success(),
        "the example's repository at {} took no commit: {}",
        dir.display(),
        stderr(&output)
    );
    true
}

/// The directory of the repository that owns the checkout at `worktree`.
fn git_common_dir(worktree: &Path) -> PathBuf {
    let output = git_command()
        .current_dir(worktree)
        .args(["rev-parse", "--git-common-dir"])
        .output()
        .expect("git should start");
    assert!(
        output.status.success(),
        "{} is not a git checkout: {}",
        worktree.display(),
        stderr(&output)
    );
    // Relative to `worktree` when git answers relatively; `join` keeps an absolute answer.
    let common = worktree.join(stdout(&output).trim());
    fs::canonicalize(&common).unwrap_or(common)
}
