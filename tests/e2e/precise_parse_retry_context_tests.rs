//! Precise retries retain discovery, detached-console context and supplied
//! shell-safe values. §FS-rhei-errors.1.2.1 §FS-rhei-errors.2

#[cfg(unix)]
use std::fs;

use super::help_target_tests::discovered;
use super::precise_parse_help_support::*;
#[cfg(unix)]
use super::state_machine_resolution_support::ticket_machine;
use super::state_machine_resolution_support::{assert_validates, rhei_in};
use super::*;

#[test]
fn precise_retry_names_the_discovered_plan_or_project() {
    for project in [false, true] {
        let dir = unique_temp_dir("rhei-796-discovered-retry");
        let source = if project { "index.panta.md" } else { "audit.rhei.md" };
        let plan = if project {
            format!("# Panta: Audit\n{RETIRED}")
        } else {
            format!("# Rhei: Audit\n{RETIRED}\n## Tasks\n\n{TASK}")
        };
        write_fixture_file(&dir, source, &plan);
        if project {
            write_fixture_file(
                &dir,
                "audit.rhei.md",
                &format!("# Rhei: Audit\n\n## Tasks\n\n{TASK}"),
            );
        }
        let run = refuse(&dir, &["validate"]);
        let (help, message) = help_and_message(&run, false);
        let target = if project { discovered(&dir) } else { discovered(&dir.join(source)) };
        assert!(
            help.ends_with(&format!(
                "re-run: rhei validate {}",
                shell_quote(&target.display().to_string())
            )),
            "{help}"
        );
        assert!(help.contains(&format!("delete line 2 of {source}")), "{help}");
        assert!(no_generic_guidance(&help, &message), "{message}\n{help}");
        write_fixture_file(&dir, source, &plan.replacen(RETIRED, "", 1));
        let elsewhere = dir.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        assert_validates(&rhei_in(
            &elsewhere,
            &dir.join(".home"),
            &["validate", target.to_str().unwrap()],
        ));
    }
}

#[cfg(unix)]
fn retry_words(help: &str) -> Vec<String> {
    let retry = help.split_once("re-run:").expect("retry after edit").1.trim();
    let output = std::process::Command::new("sh")
        .args(["-c", &format!("printf '%s\\0' {retry}")])
        .env("cash", "EXPANDED")
        .output()
        .expect("read the offered words without executing rhei");
    assert!(output.status.success(), "{help}: {:?}", output.stderr);
    String::from_utf8(output.stdout).unwrap().split_terminator('\0').map(str::to_owned).collect()
}

#[cfg(unix)]
#[test]
fn precise_foreground_retry_preserves_argument_order_and_quoted_paths() {
    let dir = unique_temp_dir("rhei-796-foreground-retry");
    let parent = "plans $cash 'quoted'";
    fs::create_dir_all(dir.join(parent)).unwrap();
    let target = format!("./{parent}/audit.rhei.md");
    let machine = format!("./{parent}/machine.yaml");
    write_fixture_file(&dir, &target, &format!("# Rhei: Audit\n{RETIRED}\n## Tasks\n\n{TASK}"));
    write_fixture_file(&dir, &machine, &ticket_machine("audit"));
    for args in [
        vec!["--state-machine", &machine, "list", "--terminal", &target],
        vec!["list", "--terminal", &target, "--state-machine", &machine],
    ] {
        let run = refuse(&dir, &args);
        let (help, _) = help_and_message(&run, false);
        let expected: Vec<_> =
            std::iter::once("rhei").chain(args.iter().copied()).map(str::to_owned).collect();
        assert_eq!(retry_words(&help), expected, "{help}");
    }
}

/// Observe the child's guidance through its marker; never launch a detached run
/// or replay the offered headless command. §FS-rhei-errors.1.2.1
#[cfg(unix)]
#[test]
fn precise_detached_retry_restores_launcher_flags_and_absolute_unresolved_paths() {
    let dir = unique_temp_dir("rhei-796-detached-retry");
    let real = dir.join("real");
    fs::create_dir_all(&real).unwrap();
    let alias = "plans $cash 'quoted'";
    std::os::unix::fs::symlink(&real, dir.join(alias)).unwrap();
    let target = format!("./{alias}/audit.rhei.md");
    let machine = format!("./{alias}/machine.yaml");
    write_fixture_file(
        &real,
        "audit.rhei.md",
        &format!("# Rhei: Audit\n{RETIRED}\n## Tasks\n\n{TASK}"),
    );
    write_fixture_file(&real, "machine.yaml", &ticket_machine("audit"));
    for before in [false, true] {
        let mut args = vec!["run", target.as_str(), "--dry-run", "--no-tui", "--no-callbacks"];
        if before {
            args.splice(0..0, ["--state-machine", machine.as_str()]);
        } else {
            args.extend(["--state-machine", machine.as_str()]);
        }
        let output = rhei_command(dir.join(".home"))
            .current_dir(&dir)
            .args(&args)
            .env("RHEI_HEADLESS_CHILD", "--headless,--json,--json-agent-output")
            .output()
            .expect("observe detached guidance without a launch");
        let run = CliRun::from(&output);
        assert_eq!(run.status.code(), Some(1), "{}", run.stderr);
        let (help, message) = help_and_message(&run, false);
        assert!(help.contains("delete line 2"), "{help}");
        assert!(no_generic_guidance(&help, &message), "{message}\n{help}");
        let words = retry_words(&help);
        let mut expected: Vec<String> =
            std::iter::once("rhei").chain(args.iter().copied()).map(str::to_owned).collect();
        for (relative, file) in [(&target, "audit.rhei.md"), (&machine, "machine.yaml")] {
            let index = expected.iter().position(|word| word == relative).unwrap();
            expected[index] = discovered(&dir).join(alias).join(file).display().to_string();
        }
        let run_at = expected.iter().position(|word| word == "run").unwrap();
        expected.splice(
            run_at + 1..run_at + 1,
            ["--headless", "--json", "--json-agent-output"].map(str::to_owned),
        );
        assert_eq!(words, expected, "{help}");
        assert_eq!(words.iter().filter(|word| *word == "--state-machine").count(), 1, "{help}");
    }
}

#[cfg(unix)]
#[test]
fn precise_retry_keeps_an_option_like_plan_operand_protected() {
    let dir = unique_temp_dir("rhei-796-terminated-retry");
    write_fixture_file(
        &dir,
        "--audit.rhei.md",
        &format!("# Rhei: Audit\n{RETIRED}\n## Tasks\n\n{TASK}"),
    );
    let args = ["list", "--terminal", "--", "--audit.rhei.md"];
    let run = refuse(&dir, &args);
    let (help, _) = help_and_message(&run, false);
    assert_eq!(
        retry_words(&help),
        ["rhei", "list", "--terminal", "--", "--audit.rhei.md"],
        "{help}"
    );
}
