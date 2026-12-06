//! A narrowed reset records a ledger only when it deletes it.
//! Port of the #847 reproducer's disk/event comparison over the supervision
//! example, using absolute plan paths to keep #844 outside this regression.
//! §FS-rhei-evidence.10.1 §FS-rhei-reset.2.5.5

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::evidence_support::every_file;
use super::{
    assert_all_tasks_in_state, assert_success, copy_dir_recursive, python_command, repo_root,
    rhei_command, unique_temp_dir, CliRun, TestDir,
};

const LEDGER: &str = "runtime/state-transitions.log";

fn command(root: &Path, args: &[&str]) {
    let machine = root.join("states.yaml");
    let output = rhei_command(root.parent().expect("fixture parent").join("home"))
        .current_dir(root.parent().expect("fixture parent"))
        .arg("--state-machine")
        .arg(machine)
        .args(args)
        .output()
        .expect("rhei starts");
    assert_success(&CliRun::from(&output));
}

fn completed_example(case: &str) -> (TestDir, PathBuf) {
    let dir = unique_temp_dir(&format!("rhei-847-ledger-event-{case}"));
    let root = dir.join("ss");
    copy_dir_recursive(&repo_root().join("examples/subtree-supervision"), &root);
    // Plain canonical form: a Windows verbatim prefix is #844's spelling issue, not this one.
    let root = rhei_core::platform::canonical_path(&root).expect("absolute plan root");
    // Use the suite's interpreter selection on platforms without python3.
    let settings_path = root.join(".agent-grounds/rhei/settings.json");
    let mut settings: serde_json::Value =
        serde_json::from_slice(&fs::read(&settings_path).expect("settings")).expect("JSON");
    settings["agents"]["mock"]["command"][0] = python_command().into();
    fs::write(settings_path, settings.to_string()).expect("fixture settings");
    command(&root, &["run", root.to_str().expect("root"), "--no-tui", "--no-callbacks"]);
    assert_all_tasks_in_state(&root, &root.join("states.yaml"), "completed");
    assert_eq!(ledger_rows(&root).len(), 9, "the completed example owns nine ledger rows");
    assert!(root.join("runtime/evidence/runs").is_dir(), "the run must leave evidence");
    (dir, root)
}

fn ledger_rows(root: &Path) -> Vec<String> {
    fs::read_to_string(root.join(LEDGER))
        .expect("ledger present")
        .lines()
        .map(str::to_owned)
        .collect()
}

fn files_outside_evidence(root: &Path) -> BTreeSet<String> {
    every_file(root)
        .into_iter()
        .map(|(path, _)| path.strip_prefix(root).expect("under root").to_path_buf())
        .filter(|path| !path.starts_with("runtime/evidence"))
        .map(|path| path.to_str().expect("fixture path").replace('\\', "/"))
        .collect()
}

fn reset(root: &Path, task: &str, closure: &[&str]) -> (BTreeSet<String>, Vec<String>) {
    let before = files_outside_evidence(root);
    command(root, &["reset", root.to_str().expect("root"), "--task", task, "--yes"]);
    let after = files_outside_evidence(root);
    let gone: BTreeSet<String> = before.difference(&after).cloned().collect();
    let events: Vec<serde_json::Value> = every_file(&root.join("runtime/evidence/events"))
        .into_iter()
        .map(|(_, bytes)| serde_json::from_slice::<serde_json::Value>(&bytes).expect("event JSON"))
        .filter(|event| event["kind"] == "reset")
        .collect();
    assert_eq!(events.len(), 1, "one persisted reset event");
    assert_eq!(events[0]["tickets"], serde_json::json!(closure), "the real reset closure");
    let removed: Vec<String> = events[0]["removed"]
        .as_array()
        .expect("removed paths")
        .iter()
        .map(|path| path.as_str().expect("path string").to_owned())
        .collect();
    eprintln!("{task}: files gone: {}; paths in removed: {}", gone.len(), removed.len());
    (gone, removed)
}

fn assert_disk_event_agreement(gone: &BTreeSet<String>, removed: &[String]) {
    let recorded: BTreeSet<String> = removed.iter().cloned().collect();
    assert_eq!(recorded.len(), removed.len(), "removed paths must not repeat");
    let missing: Vec<_> = gone.difference(&recorded).collect();
    let extra: Vec<_> = recorded.difference(gone).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "disk/event disagreement: gone but not recorded: {missing:?}; recorded but not gone: {extra:?}"
    );
}

/// Pruning all owners deletes the ledger, so the event must account for it
/// exactly once along with every other disappeared file. §FS-rhei-evidence.10.1
#[test]
fn narrowed_reset_records_deleted_ledger_exactly_once() {
    let (_dir, root) = completed_example("deleted");
    let (gone, removed) = reset(&root, "ss.1.1", &["ss.1", "ss.1.1", "ss.1.2", "ss.1.3", "ss.1.4"]);
    assert!(!root.join(LEDGER).exists(), "pruning the last rows must delete the ledger");
    assert!(gone.contains(LEDGER), "the ledger existed before and disappeared during reset");
    // First show that the ledger is the only discrepancy, as in the filed reproducer.
    let other_gone = gone.iter().filter(|path| path.as_str() != LEDGER).cloned().collect();
    let other_removed: Vec<_> =
        removed.iter().filter(|path| path.as_str() != LEDGER).cloned().collect();
    assert_disk_event_agreement(&other_gone, &other_removed);
    assert_eq!(
        removed.iter().filter(|path| path.as_str() == LEDGER).count(),
        1,
        "reset deleted {LEDGER}, but removed must record it exactly once"
    );
    assert_disk_event_agreement(&gone, &removed);
}

/// Rewriting the ledger keeps the other children's rows and does not count
/// the file as removed. §FS-rhei-evidence.10.1
#[test]
fn narrowed_reset_omits_retained_ledger_from_removed() {
    let (_dir, root) = completed_example("retained");
    let before = ledger_rows(&root);
    let (gone, removed) = reset(&root, "ss.1.4", &["ss.1", "ss.1.4"]);
    let expected: Vec<_> = before
        .into_iter()
        .filter(|row| ["ss.1.1 ", "ss.1.2 ", "ss.1.3 "].iter().any(|id| row.starts_with(id)))
        .collect();
    assert_eq!(expected.len(), 3, "three untargeted rows survive");
    assert_eq!(ledger_rows(&root), expected, "untargeted rows are preserved in order");
    assert!(!removed.iter().any(|path| path == LEDGER), "a rewritten ledger was not deleted");
    assert_disk_event_agreement(&gone, &removed);
}

/// A ledger absent before reset cannot be reported as deleted by it.
/// §FS-rhei-evidence.10.1
#[test]
fn narrowed_reset_omits_already_absent_ledger_from_removed() {
    let (_dir, root) = completed_example("absent");
    fs::remove_file(root.join(LEDGER)).expect("remove ledger before reset");
    let (gone, removed) = reset(&root, "ss.1.1", &["ss.1", "ss.1.1", "ss.1.2", "ss.1.3", "ss.1.4"]);
    assert!(!root.join(LEDGER).exists(), "the reset leaves the absent ledger absent");
    assert!(!gone.contains(LEDGER), "the ledger was already absent");
    assert!(!removed.iter().any(|path| path == LEDGER), "reset did not delete this ledger");
    assert_disk_event_agreement(&gone, &removed);
}
