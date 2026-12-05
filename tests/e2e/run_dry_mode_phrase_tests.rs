//! A dry run ends with the one terminal phrase whichever execution mode runs it.
//! §FS-rhei-run-report.3.5 fixes `Dry run complete - no agents were spawned.` with
//! no mode qualifier; §FS-rhei-run.3 selects callback mode for `--no-agent` and
//! `--no-program`, so both modes must close a dry run with that line.

use super::*;

const DRY_RUN_PHRASE: &str = "Dry run complete - no agents were spawned.";

fn program_fixture() -> (TestDir, PathBuf, PathBuf) {
    let dir = unique_temp_dir("rhei-806-dry-mode-phrase");
    let machine = write_fixture_file(
        &dir,
        "states.yaml",
        "name: dry-mode-phrase\nversion: 1\nstates:\n  \
         draft: {initial: true, description: Build, program: \"true\"}\n  \
         done: {final: true, description: Done}\n\
         transitions:\n  - {from: draft, to: done}\n",
    );
    let plan = write_fixture_file(
        &dir,
        "plan.rhei.md",
        "# Rhei: Dry run phrase\n\n## Tasks\n\n### Task 1: Build it\n**State:** draft\n",
    );
    (dir, plan, machine)
}

fn closing_line(result: &CliRun) -> Option<&str> {
    result.stdout.lines().map(str::trim).rfind(|line| line.starts_with("Dry run complete"))
}

#[test]
#[ignore = "red until #806: callback-mode dry run ends with a different phrase than \
            §FS-rhei-run-report.3.5; implement removes this"]
fn every_execution_mode_ends_a_dry_run_with_the_report_phrase() {
    let (_dir, plan, machine) = program_fixture();
    for (mode, args) in [
        ("agent mode", &["--dry-run"][..]),
        ("callback mode (--no-program)", &["--dry-run", "--no-program"][..]),
        ("callback mode (--no-agent)", &["--dry-run", "--no-agent"][..]),
    ] {
        let result = run_cli("run", &plan, &machine, args);
        assert_success(&result);
        assert_eq!(
            closing_line(&result),
            Some(DRY_RUN_PHRASE),
            "{mode} must close a dry run with §FS-rhei-run-report.3.5's phrase\nstdout:\n{}\nstderr:\n{}",
            result.stdout,
            result.stderr
        );
    }
}
