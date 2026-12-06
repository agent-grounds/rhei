//! A narrowed reset encodes removed files relative to the run root, for every
//! plan spelling and command cwd. §FS-rhei-evidence.10.1 §FS-rhei-evidence.1.2
//! Verification still distinguishes pruning from loss. §FS-rhei-verify.3

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use super::evidence_support::{every_file, only_manifest};
use super::{copy_dir_recursive, python_command, repo_root, rhei_command, unique_temp_dir, CliRun};

fn command(parent: &Path, cwd: &Path, args: &[&str]) -> CliRun {
    let output =
        rhei_command(parent.join(".home")).current_dir(cwd).args(args).output().expect("rhei runs");
    CliRun::from(&output)
}

fn successful(parent: &Path, cwd: &Path, args: &[&str]) {
    let result = command(parent, cwd, args);
    assert!(
        result.status.success(),
        "fixture: {args:?} in {} exited {}\n{}\n{}",
        cwd.display(),
        result.status,
        result.stdout,
        result.stderr
    );
}

/// Port of rhei.158's run/reset/verify reproducer, with an inside-root control.
/// The actual example creates the logs and manifest; no evidence is fabricated.
fn reset_case(spelling: &str) -> BTreeSet<String> {
    let parent = unique_temp_dir(&format!("rhei-844-reset-{spelling}"));
    let root = parent.join("ss");
    copy_dir_recursive(&repo_root().join("examples/subtree-supervision"), &root);
    let root = fs::canonicalize(root).expect("absolute fixture root");
    // The example uses python3; the harness knows the interpreter on Windows too.
    let settings_path = root.join(".agent-grounds/rhei/settings.json");
    let mut settings: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&settings_path).expect("settings"))
            .expect("settings JSON");
    settings["agents"]["mock"]["command"][0] = python_command().into();
    fs::write(settings_path, settings.to_string()).expect("fixture interpreter");

    successful(
        &parent,
        &parent,
        &["--state-machine", "ss/states.yaml", "run", "ss", "--no-tui", "--no-callbacks"],
    );
    let (_, manifest) = only_manifest(&root.join("runtime/evidence"));
    let manifest_paths: BTreeSet<String> = manifest["files"]
        .as_array()
        .expect("manifest files")
        .iter()
        .map(|entry| entry["path"].as_str().expect("manifest path").to_owned())
        .collect();
    for path in &manifest_paths {
        assert!(root.join(path).is_file(), "fixture: manifest file exists before reset: {path}");
    }
    let before = every_file(&root.join("runtime"));
    let (cwd, plan) = match spelling {
        "absolute" => (parent.as_ref(), root.to_str().expect("fixture path")),
        "inside" => (root.as_path(), "."),
        "relative" => (parent.as_ref(), "ss"),
        _ => panic!("unknown plan spelling"),
    };
    let machine = root.join("states.yaml");
    successful(
        &parent,
        cwd,
        &[
            "--state-machine",
            machine.to_str().expect("machine path"),
            "reset",
            plan,
            "--task",
            "ss.1.1",
            "--yes",
        ],
    );
    let expected_removed: BTreeSet<String> = before
        .iter()
        .filter(|(path, _)| !path.exists())
        .map(|(path, _)| {
            path.strip_prefix(&root).expect("under root").to_string_lossy().replace('\\', "/")
        })
        .collect();
    let removed_manifest: BTreeSet<_> =
        manifest_paths.intersection(&expected_removed).cloned().collect();
    assert!(
        removed_manifest.iter().any(|path| path.starts_with("runtime/logs/")),
        "fixture: reset really removed manifest logs: {removed_manifest:?}"
    );
    let events: Vec<serde_json::Value> = every_file(&root.join("runtime/evidence/events"))
        .iter()
        .map(|(_, bytes)| serde_json::from_slice(bytes).expect("event JSON"))
        .filter(|event: &serde_json::Value| event["kind"] == "reset")
        .collect();
    assert_eq!(events.len(), 1, "one narrowed reset event");
    let removed: BTreeSet<String> = events[0]["removed"]
        .as_array()
        .expect("removed array")
        .iter()
        .map(|path| path.as_str().expect("removed path").to_owned())
        .collect();
    assert!(
        events[0]["runs"].as_array().expect("event runs").contains(&manifest["run_id"]),
        "fixture: reset event covers the completed run"
    );
    let verify = command(&parent, &parent, &["verify", "ss"]);
    println!(
        "{spelling}: run/reset exited 0; removed={removed:?}\nverify ss exited {}\n{}\n{}",
        verify.status, verify.stdout, verify.stderr
    );
    assert!(
        !removed.is_empty() && removed.is_subset(&expected_removed),
        "{spelling}: reset event must encode removed files relative to the run root; \
         verify ss exited {}\n{}\n{}",
        verify.status,
        verify.stdout,
        verify.stderr
    );
    assert_eq!(
        removed.intersection(&manifest_paths).cloned().collect::<BTreeSet<_>>(),
        removed_manifest,
        "removed event keys match the removed manifest entries"
    );
    assert!(verify.status.success(), "{spelling}: {}\n{}", verify.stdout, verify.stderr);
    assert!(!verify.stdout.contains("MISSING "), "{}", verify.stdout);
    for path in &removed_manifest {
        assert!(verify.stdout.contains(&format!("PRUNED {path}")), "{path}: {}", verify.stdout);
    }
    removed
}

/// Both controls must succeed before the relative-parent case can pin the bug.
/// §FS-rhei-evidence.10.1 §FS-rhei-verify.3
#[test]
#[ignore = "red until #844: relative-parent reset records run-root-relative paths; implement removes this"]
fn narrowed_reset_evidence_paths_are_independent_of_plan_spelling_and_cwd() {
    let absolute = reset_case("absolute");
    let inside = reset_case("inside");
    assert_eq!(inside, absolute, "inside-root and absolute-parent resets remove the same paths");
    let relative = reset_case("relative");
    assert_eq!(relative, absolute, "relative-parent reset removes the same paths as both controls");
}
