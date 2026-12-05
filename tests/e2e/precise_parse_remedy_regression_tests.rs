//! Precise edits survive combined reporting, run attribution and nested target
//! scopes. §FS-rhei-errors.1.2 §FS-rhei-errors.1.7 §FS-rhei-plan-language.2.2

use std::fs;

use super::precise_parse_help_support::*;
use super::state_machine_resolution_support::{assert_validates, rhei_in, ticket_machine};
use super::*;

#[test]
fn combined_parse_help_keeps_both_edits_in_both_orders_and_scopes() {
    for (fields, retired_line) in
        [("**State:** pending\n**States:** old\n", 5), ("**States:** old\n**State:** pending\n", 4)]
    {
        for move_task in [false, true] {
            let dir = unique_temp_dir("rhei-796-combined-help");
            write_fixture_file(&dir, "index.panta.md", "# Panta: Audit\n");
            let mut plan = format!("# Rhei: Audit\n\n### Task 1: Book\n{fields}");
            if move_task {
                plan.push_str("\n## Tasks\n\n### Task 2: Pack\n**State:** pending\n");
            }
            write_fixture_file(&dir, "audit.rhei.md", &plan);
            for target in ["audit.rhei.md", "index.panta.md"] {
                let run = refuse(&dir, &["validate", target]);
                let (help, message) = help_and_message(&run, false);
                let edit = if move_task {
                    "move the task at line 3 under `## Tasks`"
                } else {
                    "add a `## Tasks` line above line 3"
                };
                assert!(help.contains(&format!("{edit} in audit.rhei.md")), "{help}");
                assert!(
                    help.contains(&format!("delete line {retired_line} of audit.rhei.md")),
                    "{help}"
                );
                assert!(no_generic_guidance(&help, &message), "{message}\n{help}");
                assert_eq!(help.matches("re-run:").count(), 1, "{help}");
                assert!(help.ends_with(&format!("re-run: rhei validate {target}")), "{help}");
            }
        }
    }
}

#[test]
fn repeated_retired_lines_keep_every_deletion() {
    let dir = unique_temp_dir("rhei-796-repeated-deletions");
    write_fixture_file(
        &dir,
        "audit.rhei.md",
        &format!("# Rhei: Audit\n{RETIRED}{RETIRED}\n## Tasks\n\n{TASK}"),
    );
    let run = refuse(&dir, &["validate", "audit.rhei.md"]);
    let (help, message) = help_and_message(&run, false);
    for line in [2, 3] {
        assert!(help.contains(&format!("delete line {line} of audit.rhei.md")), "{help}");
    }
    assert_eq!(help.matches("re-run:").count(), 1, "{help}");
    assert!(help.ends_with("re-run: rhei validate audit.rhei.md"), "{help}");
    assert!(no_generic_guidance(&help, &message), "{message}\n{help}");
}

#[test]
fn run_keeps_the_parser_remedy_after_a_task_shaped_prose_heading() {
    let dir = unique_temp_dir("rhei-796-run-prose-heading");
    let plan = format!("# Rhei: Audit\n\n## Notes\n### Task 99: Historical example\nSome prose.\n{RETIRED}\n## Tasks\n\n{TASK}");
    write_fixture_file(&dir, "audit.rhei.md", &plan);
    let args = ["run", "audit.rhei.md", "--dry-run", "--no-tui", "--no-callbacks"];
    let run = refuse(&dir, &args);
    let (help, message) = help_and_message(&run, false);
    assert!(help.contains("delete line 6 of audit.rhei.md"), "{help}");
    assert!(help.ends_with(&format!("re-run: rhei {}", args.join(" "))), "{help}");
    assert!(!help.contains("task body"), "{help}");
    assert!(no_generic_guidance(&help, &message), "{message}\n{help}");
    write_fixture_file(&dir, "audit.rhei.md", &plan.replacen(RETIRED, "", 1));
    assert_validates(&rhei_in(&dir, &dir.join(".home"), &["validate", "audit.rhei.md"]));
}

#[test]
fn existing_instantiate_host_keeps_the_original_invocation() {
    let dir = unique_temp_dir("rhei-796-instantiate-host");
    for name in ["template", "host"] {
        let root = dir.join(name);
        fs::create_dir_all(root.join("tasks")).unwrap();
        write_fixture_file(&root, "index.rhei.md", &format!("# Rhei: {name}\n"));
        write_fixture_file(&root, "states.yaml", &ticket_machine("audit"));
        let id = if name == "template" { 1 } else { 2 };
        write_fixture_file(
            &root.join("tasks"),
            "01.md",
            &format!("### Task {id}: Book\n**State:** pending\n"),
        );
    }
    write_fixture_file(
        &dir.join("template"),
        "template.yaml",
        "name: template\nversion: 1\ndescription: Review fixture\n",
    );
    write_fixture_file(&dir.join("host"), "index.rhei.md", &format!("# Rhei: Host\n{RETIRED}"));
    let args = ["instantiate", "./template", "--into", "./host", "--dry-run"];
    let run = refuse(&dir, &args);
    let (help, message) = help_and_message(&run, false);
    assert!(help.replace('\\', "/").contains("delete line 2 of host/index.rhei.md"), "{help}");
    assert!(help.ends_with(&format!("re-run: rhei {}", args.join(" "))), "{help}");
    assert!(no_generic_guidance(&help, &message), "{message}\n{help}");
    write_fixture_file(&dir.join("host"), "index.rhei.md", "# Rhei: Host\n");
    let repaired = rhei_in(&dir, &dir.join(".home"), &args);
    assert_success(&repaired);
    assert!(repaired.stdout.contains("would be placed"), "{}", repaired.stdout);
}
