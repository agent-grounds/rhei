//! Remedy-carrying refusals close with that remedy and the caller's retry,
//! without generic advice pointing elsewhere. §FS-rhei-errors.1.2
//! §FS-rhei-plan-language.2.2 §FS-rhei-errors.1.7

use super::precise_parse_help_support::*;
use super::state_machine_resolution_support::{assert_validates, rhei_in};
use super::*;

macro_rules! retired_command_case {
    ($name:ident, $command:literal) => {
        #[test]
        #[ignore = "red until #796: retired-line help must carry deletion and the invoking retry; implement removes this"]
        fn $name() {
            let mut defects = Vec::new();
            for kind in ["single", "workspace", "manifest"] {
                let dir = unique_temp_dir(concat!("796-", $command));
                defects.extend(retired_defects(&dir, $command, kind));
            }
            assert!(defects.is_empty(), "{}", defects.join("\n\n"));
        }
    };
}

retired_command_case!(retired_validate_closes_with_deletion, "validate");
retired_command_case!(retired_list_closes_with_deletion, "list");
retired_command_case!(retired_states_closes_with_deletion, "states");
retired_command_case!(retired_render_json_closes_with_deletion, "render");
retired_command_case!(retired_transition_closes_with_deletion, "transition");
retired_command_case!(retired_run_closes_with_deletion, "run");

#[test]
#[ignore = "red until #796: deletion help must name the nested source rather than the project; implement removes this"]
fn nested_retired_help_names_the_source_document() {
    // Project-wide readers can skip broken members with a warning; validate
    // strictly loads them. Preserve that distinction and test its refusal.
    let dir = unique_temp_dir("796-nested-source");
    let defects = retired_defects(&dir, "validate", "nested");
    assert!(defects.is_empty(), "{}", defects.join("\n\n"));
}

fn task_heading_remedy(plan: &str, edit: &str, line: usize) {
    let dir = unique_temp_dir("796-task-heading");
    write_fixture_file(&dir, "audit.rhei.md", plan);
    let run = refuse(&dir, &["list", "audit.rhei.md"]);
    let (help, message) = help_and_message(&run, false);
    assert!(help.contains(edit) && help.contains("## Tasks"), "precise edit: {help}");
    assert!(help.contains(&format!("line {line}")), "heading location: {help}");
    let defects = [
        (!no_generic_guidance(&help, &message)).then_some("specific help has generic guidance"),
        (!help.contains("rhei list audit.rhei.md"))
            .then_some("retry lost the invoking list command"),
    ];
    assert!(defects.iter().all(Option::is_none), "{defects:?}\n{message}\nhelp: {help}");
}

#[test]
#[ignore = "red until #796: add-Tasks remedy must omit the structural Hint and preserve list; implement removes this"]
fn add_tasks_remedy_omits_generic_hint() {
    task_heading_remedy(&format!("# Rhei: Audit\n\n{TASK}"), "add", 3);
}

#[test]
#[ignore = "red until #796: move-task remedy must omit the structural Hint and preserve list; implement removes this"]
fn move_task_remedy_omits_generic_hint() {
    task_heading_remedy(
        &format!("# Rhei: Audit\n\n## Notes\n\n{TASK}\n## Tasks\n\n### Task 2: Pack\n**State:** pending\n"),
        "move", 5,
    );
}

/// Exercise the offered command through the shell, reading its words without
/// executing rhei, callbacks or an agent. §FS-rhei-errors.2
#[cfg(unix)]
#[test]
#[ignore = "red until #796: parse retry must retain flags and shell-sensitive target words; implement removes this"]
fn parse_retry_preserves_flags_and_shell_sensitive_path() {
    let dir = unique_temp_dir("796-quoted-retry");
    let parent = "plans $cash 'quoted'";
    std::fs::create_dir_all(dir.join(parent)).unwrap();
    let target = format!("{parent}/audit.rhei.md");
    write_fixture_file(&dir, &target, &format!("# Rhei: Audit\n{RETIRED}\n## Tasks\n\n{TASK}"));
    let args = ["list", target.as_str(), "--terminal"];
    let run = refuse(&dir, &args);
    let (help, _) = help_and_message(&run, false);
    let retry = help.split_once("re-run:").expect("retry after the edit").1.trim();
    let output = std::process::Command::new("sh")
        .args(["-c", &format!("printf '%s\\0' {retry}")])
        .env("cash", "EXPANDED")
        .current_dir(&dir)
        .output()
        .expect("split the offered command in the shell");
    assert!(output.status.success(), "{help}: {:?}", output.stderr);
    let words: Vec<&str> = std::str::from_utf8(&output.stdout)
        .unwrap()
        .split('\0')
        .filter(|word| !word.is_empty())
        .collect();
    assert_eq!(words, ["rhei", "list", target.as_str(), "--terminal"], "offered help: {help}");
}

/// Passing control, never represented as a red reproducer: applying the named
/// edit already clears the refusal on otherwise-valid documents.
#[test]
fn deleting_the_retired_line_already_clears_validation() {
    for kind in ["single", "workspace", "manifest", "nested"] {
        let dir = unique_temp_dir("796-deletion-control");
        let (target, source) = fixture(&dir, kind);
        let run = refuse(&dir, &["validate", &target]);
        let (_, message) = help_and_message(&run, false);
        assert!(message.contains("delete this line"), "{message}");
        let path = dir.join(source);
        let contents = std::fs::read_to_string(&path).unwrap();
        std::fs::write(path, contents.replacen(RETIRED, "", 1)).unwrap();
        assert_validates(&rhei_in(&dir, &dir.join(".home"), &["validate", &target]));
    }
}

/// Passing fallback control: metadata with no task heading has no specific
/// remedy and must keep the generic authoring guidance. §FS-rhei-errors.1.7
#[test]
fn plain_parse_error_keeps_fallback_guidance() {
    let dir = unique_temp_dir("796-plain-control");
    write_fixture_file(
        &dir,
        "audit.rhei.md",
        &format!("# Rhei: Audit\n\n## Notes\n**State:** pending\n\n## Tasks\n\n{TASK}"),
    );
    let run = refuse(&dir, &["validate", "audit.rhei.md"]);
    let (help, message) = help_and_message(&run, false);
    assert!(message.contains("Metadata field appears outside a task"), "{message}");
    assert!(message.contains("check the markdown structure"), "{message}");
    assert!(
        help.contains("task metadata") && help.contains("rhei validate audit.rhei.md"),
        "{help}"
    );
}
