//! A transition may name its callback by a logical name that the machine's top-level
//! `callbacks:` mapping resolves, and rhei runs the `cli` entry it gives. A name the
//! mapping cannot resolve is refused when the machine loads, by `rhei validate` as by
//! every other command, never at the first transition over its edge (issue #855).
//! §FS-rhei-transitions.4.7.1 §FS-rhei-transitions.4.8

use std::fs;
use std::path::PathBuf;

use super::*;

/// One ticket waiting to cross the edge the callbacks guard.
const PLAN: &str = r#"# Rhei: Callback mapping

## Tasks

### Task 1: Cross a logically named callback
**State:** pending
"#;

/// A callback that records which one it is and the move it saw beside itself, ending
/// each line in `\n` on Windows too.
const HOOK: &str = r#"import os
import pathlib
import sys

sys.stdin.read()
line = '%s %s->%s\n' % (sys.argv[1], os.environ['RHEI_FROM_STATE'], os.environ['RHEI_TO_STATE'])
with open(pathlib.Path(__file__).with_name('hooks.log'), 'a', newline='') as log:
    log.write(line)
"#;

/// A plan whose `pending -> work` edge names its `on_leave` by `on_leave`, with an
/// inline `cli:` `on_enter` and `callbacks` at the machine's root as given. In
/// `callbacks`, `HOOK_ENTRY` stands for the entry that runs the hook as `prepare`.
struct Case {
    dir: TestDir,
    plan: PathBuf,
    machine: PathBuf,
}

impl Case {
    fn new(prefix: &str, on_leave: &str, callbacks: &str) -> Self {
        let dir = unique_temp_dir(prefix);
        let hook = dir.join("hook.py");
        fs::write(&hook, HOOK).expect("write the hook");
        let enter = serde_json::to_string(&format!("cli:{} enter", fixture_command_line(&hook)))
            .expect("serialize the on_enter");
        let entry = serde_json::to_string(&format!("{} prepare", fixture_command_line(&hook)))
            .expect("serialize the entry");
        let callbacks = callbacks.replace("HOOK_ENTRY", &entry);
        let machine = format!(
            r#"name: callback-mapping
version: 1
states:
  pending:
    initial: true
    description: Not started
  work:
    description: Working
  done:
    final: true
    description: Done
transitions:
  - from: pending
    to: work
    on_leave: {on_leave}
    on_enter: {enter}
  - from: work
    to: done
{callbacks}"#
        );
        let plan = write_fixture_file(&dir, "plan.rhei.md", PLAN);
        let machine = write_fixture_file(&dir, "states.yaml", &machine);
        Self { dir, plan, machine }
    }

    fn run(&self, subcommand: &str, args: &[&str]) -> CliRun {
        run_cli(subcommand, &self.plan, &self.machine, args)
    }

    fn cross(&self) -> CliRun {
        self.run("transition", &["--task", "1", "--from", "pending", "--to", "work"])
    }

    fn hooks(&self) -> String {
        fs::read_to_string(self.dir.join("hooks.log")).unwrap_or_default()
    }
}

// §FS-rhei-transitions.4.7.1 §FS-rhei-validate.4
#[test]
fn validate_refuses_a_logical_callback_name_that_callbacks_cli_does_not_map() {
    for (label, callbacks) in [
        ("no mapping", String::new()),
        (
            "another platform only",
            "callbacks:\n  nodejs:\n    prepare_activation: ./hooks/prepare.js:prepareActivation\n"
                .to_string(),
        ),
    ] {
        let case = Case::new("callback-mapping-unmapped", "prepare_activation", &callbacks);

        for result in [case.run("validate", &[]), case.cross()] {
            assert!(
                !result.status.success(),
                "{label}: the machine is refused; got:\n{}",
                result.stdout
            );
            assert_stderr_contains(
                &result,
                "the edge 'pending -> work' has on_leave 'prepare_activation'",
            );
            assert_stderr_contains(&result, "callbacks.cli");
        }
        assert_eq!(fs::read_to_string(&case.plan).expect("read the plan"), PLAN, "{label}");
        assert_eq!(case.hooks(), "", "{label}: no callback of the edge ran");
    }
}

// §FS-rhei-transitions.4.7.1 §FS-rhei-transitions.4.8
#[test]
fn a_logical_callback_name_runs_the_command_its_cli_entry_gives() {
    let callbacks = "callbacks:\n  cli:\n    prepare_activation: HOOK_ENTRY\n  nodejs:\n    \
                     prepare_activation: ./hooks/prepare.js:prepareActivation\n";
    let case = Case::new("callback-mapping-runs", "prepare_activation", callbacks);

    assert_success(&case.run("validate", &[]));
    let result = case.cross();

    assert_success(&result);
    assert_task_state(&case.plan, &case.machine, "1", "work");
    assert_eq!(
        case.hooks(),
        "prepare pending->work\nenter pending->work\n",
        "the mapped on_leave ran, then the inline on_enter"
    );
}

// §FS-rhei-states-cmd.4 §FS-rhei-states-cmd.5
#[test]
fn rhei_states_shows_the_mapping_a_logical_name_resolves_through() {
    let callbacks =
        "callbacks:\n  cli:\n    prepare_activation: bash ./hooks/prepare.sh\n  nodejs:\n    \
                     prepare_activation: ./hooks/prepare.js:prepareActivation\n";
    let case = Case::new("callback-mapping-states", "prepare_activation", callbacks);

    let text = case.run("states", &[]);
    assert_success(&text);
    assert!(
        text.stdout.contains("pending -> work (on_leave=prepare_activation, "),
        "{}",
        text.stdout
    );
    assert!(
        text.stdout.contains(
            "Callbacks:\n  cli:\n    prepare_activation: bash ./hooks/prepare.sh\n  \
             nodejs (not run by rhei):\n    prepare_activation: ./hooks/prepare.js:prepareActivation\n"
        ),
        "the mapping is shown after the transitions:\n{}",
        text.stdout
    );

    let json = case.run("states", &["--json"]);
    assert_success(&json);
    let json: serde_json::Value = serde_json::from_str(&json.stdout).expect("states JSON parses");
    assert_eq!(
        json["callbacks"],
        serde_json::json!({
            "cli": { "prepare_activation": "bash ./hooks/prepare.sh" },
            "nodejs": { "prepare_activation": "./hooks/prepare.js:prepareActivation" },
        })
    );
    assert_eq!(json["transitions"][0]["on_leave"], "prepare_activation");

    let plain = Case::new("callback-mapping-states-plain", "\"cli:true\"", "");
    let json = plain.run("states", &["--json"]);
    let json: serde_json::Value = serde_json::from_str(&json.stdout).expect("states JSON parses");
    assert!(
        json.get("callbacks").is_none(),
        "a machine without the key carries no member:\n{json}"
    );
}
