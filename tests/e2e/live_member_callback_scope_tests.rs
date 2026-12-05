//! The callback-only loop's admission checkpoint. A seed ticket's transition
//! callback publishes a member mid-run, so the line printed by the loop that
//! `--no-agent` selects is reached, which the scheduler tests in
//! `live_member_admission_tests` do not.

use std::fs;
use std::path::{Path, PathBuf};

use super::live_member_admission_tests::write_follow_on_template;
use super::python_fixture::fixture_command_line;
use super::*;

/// A project whose only member, `seed`, has one ticket that advances by
/// callback alone; entering `finished` publishes `follow` with
/// `rhei instantiate`, the way any producer publishes a member.
fn callback_publication_project(prefix: &str) -> (TestDir, PathBuf) {
    let temp = unique_temp_dir(prefix);
    let project = temp.join("project");
    let seed = project.join("seed");
    fs::create_dir_all(seed.join("tasks")).expect("create seed member");
    write_fixture_file(&project, "index.panta.md", "# Panta: Callback Admission\n");
    let template = write_follow_on_template(&project, 1, false);
    let literal = |path: &Path| serde_json::to_string(&path.display().to_string()).unwrap();
    let publisher = write_fixture_file(
        &project,
        "publish-follow-on.py",
        &format!(
            r#"import subprocess, sys
done = subprocess.run(
    [{rhei}, 'instantiate', {template}, '--output', {follow}],
    cwd={project}, stdin=subprocess.DEVNULL, capture_output=True, text=True,
)
if done.returncode != 0:
    sys.stderr.write(done.stdout + done.stderr)
    sys.exit(done.returncode)
print('{{"success": true}}')
"#,
            rhei = literal(&rhei_binary()),
            template = literal(&template),
            follow = literal(&project.join("follow")),
            project = literal(&project),
        ),
    );
    let callback = format!("cli:{}", fixture_command_line(&publisher));
    write_fixture_file(&seed, "index.rhei.md", "# Rhei: Seed\n");
    write_fixture_file(
        &seed,
        "states.yaml",
        &format!(
            "name: seed-callback\nversion: 1\nstates:\n  publish:\n    initial: true\n  \
             finished:\n    final: true\ntransitions:\n  - from: publish\n    to: finished\n    \
             on_enter: '{}'\n",
            callback.replace('\'', "''")
        ),
    );
    write_fixture_file(&seed, "tasks/01-seed.md", "### Task 1: Seed\n**State:** publish\n");
    (temp, project)
}

fn run_callback_loop(project: &Path, args: &[&str]) -> CliRun {
    let output = rhei_command(project.join(".home"))
        .current_dir(project)
        .args(["run", ".", "--no-agent", "--no-tui"])
        .args(args)
        .output()
        .expect("project run should start");
    CliRun::from(&output)
}

/// Unrestricted, the callback loop admits `follow` with today's line; narrowed
/// to `seed`, it names `follow` as locked and not scheduled and never admitted.
// §FS-rhei-panta.6.2.1 §FS-rhei-run.2.5
#[test]
fn issue_760_callback_loop_reports_an_out_of_scope_member_as_locked_not_admitted() {
    let (_control_dir, control) = callback_publication_project("live-member-760-callback-control");
    let run = run_callback_loop(&control, &[]);
    let output = format!("{}{}", run.stdout, run.stderr);
    assert!(
        control.join("follow/index.rhei.md").exists(),
        "the callback published `follow`:\n{output}"
    );
    assert!(
        output.contains("Admitted 1 new rhei member(s): follow"),
        "an unrestricted callback-loop run keeps today's admission line:\n{output}"
    );

    let (_narrowed_dir, narrowed) =
        callback_publication_project("live-member-760-callback-narrowed");
    let run = run_callback_loop(&narrowed, &["--rhei", "seed"]);
    assert_success(&run);
    let output = format!("{}{}", run.stdout, run.stderr);
    assert!(
        narrowed.join("follow/index.rhei.md").exists(),
        "the callback published `follow`:\n{output}"
    );
    assert!(
        !output.lines().any(|l| l.contains("Admitted") && l.contains("follow")),
        "a narrowed callback-loop run must not report `follow` as admitted:\n{output}"
    );
    assert!(
        output.lines().any(|l| l.contains("follow")
            && l.contains("not scheduled")
            && l.contains("outside the --rhei scope")),
        "a narrowed callback-loop run must name `follow` as locked and not scheduled:\n{output}"
    );
}
