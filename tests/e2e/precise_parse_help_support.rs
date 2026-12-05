//! Fixtures and assertions for precise parse remedies. §FS-rhei-errors.1.2

use std::fs;
use std::path::Path;

use super::state_machine_resolution_support::{member, project, rhei_in};
use super::*;

pub(super) const RETIRED: &str = "**States:** rhei\n";
pub(super) const TASK: &str = "### Task 1: Book the trains\n**State:** pending\n";

/// All three document grammars that refuse the retired line. The fourth case
/// reads a broken member through an otherwise-valid project manifest.
pub(super) fn fixture(dir: &Path, kind: &str) -> (String, String) {
    match kind {
        "single" => {
            write_fixture_file(
                dir,
                "audit.rhei.md",
                &format!("# Rhei: Audit\n{RETIRED}\n## Tasks\n\n{TASK}"),
            );
            ("audit.rhei.md".into(), "audit.rhei.md".into())
        }
        "workspace" => {
            fs::create_dir_all(dir.join("audit/tasks")).unwrap();
            write_fixture_file(
                &dir.join("audit"),
                "index.rhei.md",
                &format!("# Rhei: Audit\n{RETIRED}"),
            );
            write_fixture_file(&dir.join("audit/tasks"), "01.md", TASK);
            ("audit".into(), "audit/index.rhei.md".into())
        }
        "manifest" | "nested" => {
            let root = project(dir, (kind == "manifest").then_some("rhei"));
            member(&root, "audit", (kind == "nested").then_some("rhei"), "pending");
            if kind == "nested" {
                write_fixture_file(
                    &root.join("audit"),
                    "index.rhei.md",
                    &format!("# Rhei: Audit\n\n## Notes\n\nContext.\n{RETIRED}"),
                );
            }
            let source = if kind == "nested" {
                "project/audit/index.rhei.md"
            } else {
                "project/index.panta.md"
            };
            ("project/index.panta.md".into(), source.into())
        }
        _ => panic!("unknown fixture {kind}"),
    }
}

pub(super) fn invocation<'a>(command: &'a str, target: &'a str) -> Vec<&'a str> {
    let mut args = vec![command, target];
    match command {
        "render" => args.extend(["--format", "json"]),
        "transition" => args.extend([
            "--task",
            "audit.1",
            "--from",
            "pending",
            "--to",
            "in-progress",
            "--no-callbacks",
        ]),
        "run" => args.push("--dry-run"),
        _ => {}
    }
    args
}

pub(super) fn refuse(dir: &Path, args: &[&str]) -> CliRun {
    let run = rhei_in(dir, &dir.join(".home"), args);
    assert_eq!(run.status.code(), Some(1), "{args:?}:\n{}\n{}", run.stdout, run.stderr);
    run
}

pub(super) fn help_and_message(run: &CliRun, json: bool) -> (String, String) {
    if json {
        assert!(run.stdout.is_empty(), "a failed JSON render writes no successful output");
        let doc: serde_json::Value =
            serde_json::from_str(&run.stderr).expect("JSON error envelope");
        let error = doc["error"].as_object().expect("error remains an object");
        assert_eq!(error.len(), 2, "keep the message/help error shape: {doc}");
        (
            error["help"].as_str().expect("string error.help").into(),
            error["message"].as_str().expect("string error.message").into(),
        )
    } else {
        let (message, help) = run.stderr.split_once("help:").expect("a refusal carries help");
        (help.trim().into(), message.into())
    }
}

pub(super) fn no_generic_guidance(help: &str, message: &str) -> bool {
    !help.contains("task metadata") && !message.contains("check the markdown structure")
}

/// Return all defects, so one failed remedy does not hide another command or
/// document grammar in the matrix. §FS-rhei-plan-language.2.2
pub(super) fn retired_defects(dir: &Path, command: &str, kind: &str) -> Vec<String> {
    let (target, source) = fixture(dir, kind);
    let args = invocation(command, &target);
    let run = refuse(dir, &args);
    let (help, message) = help_and_message(&run, command == "render");
    assert!(message.contains("delete this line"), "must reach the retired-line refusal: {message}");
    let line = if kind == "nested" { 6 } else { 2 };
    let line_text = format!("line {line}");
    assert!(message.contains(&line_text) || message.contains(&format!(":{line}")), "{message}");
    let normalized_help = help.replace('\\', "/");
    let mut defects = Vec::new();
    if !(help.contains("delete") && help.contains(&line_text) && normalized_help.contains(&source))
    {
        defects.push(format!(
            "{kind}/{command}: help must delete {line_text} of {source}; got: {help}"
        ));
    }
    if !no_generic_guidance(&help, &message) {
        defects.push(format!("{kind}/{command}: specific remedy has generic closing guidance:\n{message}\nhelp: {help}"));
    }
    let retry = format!("rhei {}", args.join(" "));
    if !help.contains(&retry) {
        defects.push(format!("{kind}/{command}: expected invoking retry {retry:?}; got: {help}"));
    }
    defects
}
