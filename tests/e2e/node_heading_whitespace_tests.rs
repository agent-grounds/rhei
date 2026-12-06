//! Parser-accepted headings remain writable and bound their neighbour's result.
//! Ports the task-loading, terminal-write and result-ownership assertions from
//! the rhei.157 reproducer for #841, in both supported plan layouts.
//! §FS-rhei-plan-language.2.4 §FS-rhei-plan-language.3.8
//! §FS-rhei-complete.4.2 §FS-rhei-complete.4.3 §FS-rhei-transition-cmd.3

use std::fs;

use super::reset_invalid_plan_support::{assert_validates, listed_state, MACHINE};
use super::reset_remedy_support::RemedyWorld;

const INDEX: &str = "# Rhei: Whitespace\n\n## Context\n\nKeep the workspace context.\n";
const OTHER: &str = "  ### Task 2: Other file\n**State:** open\n\nKeep this file verbatim.\n";
const QUOTATION: &str = "~~~~markdown\n#### Task 1.1: Target\n**State:** open\n\
    ```\n#### Task 1.2: Following\n**State:** open\n~~~~\n";
const TARGET_BODY: &str = "Target body stays here.\n";
const FOLLOWING_BODY: &str = "Following body stays here.\n";
const FRONTMATTER: &str = "\
---
metadata:
  tasks:
    '1':
      quoted: |
        #### Task 1.1: Target
        **State:** open
---

";

fn heading(pattern: &str, id: &str, title: &str) -> String {
    pattern.replace("{id}", id).replace("{title}", title)
}

/// A quoted duplicate precedes the real target in both YAML and a tilde fence.
/// The shorter backtick run inside that fence must not expose its fake sibling.
/// §FS-rhei-plan-language.2.1 §FS-rhei-plan-language.2.4
fn check_terminal_write(pattern: &str, command: &str, workspace: bool, predecessor: bool) {
    let mut world = RemedyWorld::at("rhei-841-heading-whitespace", "ws");
    world.write("states.yaml", MACHINE);
    let target_heading = if predecessor {
        "#### Task 1.1: Target".to_string()
    } else {
        heading(pattern, "1.1", "Target")
    };
    let next_heading = if predecessor {
        heading(pattern, "1.2", "Following")
    } else {
        "#### Task 1.2: Following".to_string()
    };
    let parent = format!("### Task 1: Parent\n**State:** open\n\n{QUOTATION}\n");
    let following = format!("{next_heading}\n**State:** open\n\n{FOLLOWING_BODY}");
    let tasks = format!("{parent}{target_heading}\n**State:** open\n\n{TARGET_BODY}\n{following}");
    let (task_file, rhei) = if workspace {
        world.write("index.rhei.md", INDEX);
        world.write("tasks/01-tree.md", &format!("{FRONTMATTER}{tasks}"));
        world.write("tasks/02-other.md", OTHER);
        ("tasks/01-tree.md", "ws")
    } else {
        world.write(
            "plan.rhei.md",
            &format!("# Rhei: Whitespace\n{FRONTMATTER}## Tasks\n\n{tasks}"),
        );
        world.target = world.root.join("plan.rhei.md");
        ("plan.rhei.md", "plan")
    };
    let ticket = format!("{rhei}.1.1");
    let following_ticket = format!("{rhei}.1.2");

    // First establish that both real headings load as the intended nodes.
    assert_validates(&world);
    assert_eq!(listed_state(&world, &ticket), "open");
    assert_eq!(listed_state(&world, &following_ticket), "open");
    let listing = world.rhei("list", &[]);
    assert!(listing.status.success(), "list: {}", listing.stderr);
    assert!(listing.stdout.contains(&format!("Task {ticket}: Target [open]")));
    assert!(listing.stdout.contains(&format!("Task {following_ticket}: Following [open]")));

    let mut args = vec!["--task", "1.1", "--result", "finished", "--no-callbacks"];
    if command == "transition" {
        args.extend(["--from", "open", "--to", "done"]);
    }
    let run = world.rhei(command, &args);
    assert!(
        run.status.success(),
        "{command} must find parser-loaded {ticket} at {target_heading:?}:\n{}{}",
        run.stdout,
        run.stderr
    );

    let raw = fs::read_to_string(world.root.join(task_file)).expect("read rewritten task file");
    let link = format!("> **Result:** [{ticket}](runtime/results/{ticket}.md)");
    // Use the last occurrence: the same target heading is deliberately quoted.
    let target_at = raw.rfind(&target_heading).expect("raw target heading is preserved");
    let next_at = raw.rfind(&next_heading).expect("raw following heading is preserved");
    let result_at = raw.find(&link).expect("qualified result link");
    let validation = world.rhei("validate", &[]);
    assert!(
        target_at < result_at && result_at < next_at,
        "{command} wrote {ticket}'s result outside its body: result byte {result_at}, \
         following heading byte {next_at}\n{raw}\nvalidate:\n{}{}",
        validation.stdout,
        validation.stderr
    );
    assert_eq!(raw.matches(&link).count(), 1, "exactly the target's own result link");
    assert!(raw.ends_with(&following), "following heading, state and body stay verbatim:\n{raw}");
    assert!(raw.contains(&parent), "parent and fenced quotation stay verbatim:\n{raw}");
    assert!(raw[target_at..result_at].contains(TARGET_BODY));
    assert!(
        !raw[next_at..].contains("> **Result:**"),
        "no foreign result under the following task"
    );
    assert_eq!(listed_state(&world, &ticket), "done");
    assert_eq!(listed_state(&world, &following_ticket), "open");
    assert_eq!(listed_state(&world, &format!("{rhei}.1")), "open");
    let artifact = world.root.join(format!("runtime/results/{ticket}.md"));
    assert_eq!(
        fs::read_to_string(artifact).expect("qualified result artifact"),
        "## Result\n\nfinished\n\n"
    );
    assert!(!world.root.join(format!("runtime/results/{following_ticket}.md")).exists());
    assert!(validation.status.success(), "plan must validate: {}", validation.stderr);

    if workspace {
        assert_eq!(fs::read_to_string(world.root.join("tasks/02-other.md")).unwrap(), OTHER);
        let index = fs::read_to_string(world.root.join("index.rhei.md")).unwrap();
        assert!(index.starts_with("# Rhei: Whitespace\n"));
        assert!(index.ends_with("\n## Context\n\nKeep the workspace context.\n"));
        assert!(!index.contains("**State:**") && !index.contains("> **Result:**"));
    }
}

// Separate cases ensure a failed lookup cannot hide another spelling, verb,
// layout, or the independently successful-but-corrupting predecessor write.
macro_rules! regression {
    ($name:ident, $pattern:expr, $command:literal, $workspace:expr, $predecessor:expr) => {
        #[test]
        #[ignore = "red until #841: parser-accepted headings must bound terminal writes; implement removes this"]
        fn $name() {
            check_terminal_write($pattern, $command, $workspace, $predecessor);
        }
    };
}

macro_rules! heading_cases {
    ($module:ident, $pattern:expr) => {
        mod $module {
            use super::*;
            regression!(single_complete_target, $pattern, "complete", false, false);
            regression!(single_transition_target, $pattern, "transition", false, false);
            regression!(workspace_complete_target, $pattern, "complete", true, false);
            regression!(workspace_transition_target, $pattern, "transition", true, false);
            regression!(single_complete_predecessor, $pattern, "complete", false, true);
            regression!(single_transition_predecessor, $pattern, "transition", false, true);
            regression!(workspace_complete_predecessor, $pattern, "complete", true, true);
            regression!(workspace_transition_predecessor, $pattern, "transition", true, true);
        }
    };
}

heading_cases!(indented, "  #### Task {id}: {title}");
heading_cases!(tab_after_hashes, "####\tTask {id}: {title}");
heading_cases!(tab_before_id, "#### Task\t{id}: {title}");
// Pin Unicode, repeated separators, colon spacing, and surrounding trimming too.
heading_cases!(mixed_unicode, "\t ####\u{a0} \tTask\t {id}:\t\u{2003}{title} \t");
