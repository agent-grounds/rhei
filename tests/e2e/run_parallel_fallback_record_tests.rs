//! `rhei run --parallel N` lowered by the plan's file layout says so in every
//! record the run keeps, not on stderr alone: the `--json` stream,
//! `runtime/events.jsonl`, and the run report's `Mode:` line.
//!
//! The fixture is the one agent-grounds/rhei#852 reported: three top-level
//! tickets in one `tasks/01-fix.md`, one `concurrent: true` program state, run
//! with `--parallel 3 --until-idle --json`. §FS-rhei-run.2.5

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::*;

/// The issue's machine: one concurrent program state that writes its result.
const FIX_MACHINE: &str = r#"name: rhei-852-parallel-fallback
version: 1
states:
  pending:
    initial: true
    description: Do the fix
    concurrent: true
    program:
      command: ["sh", "-c", "printf 'fixed\\n' >\"$RHEI_RESULT_PATH\""]
  done: { description: Finished, final: true }
  cancelled: { description: Dropped, final: true }
transitions:
  - { from: pending, to: done, description: Fixed, exit_code: 0 }
  - { from: "*", to: cancelled, description: Dropped }
"#;

const FALLBACK: &str = "Falling back to sequential execution";
const SHARED: &str = "schedules tickets from the same rhei file";

fn ticket(n: usize) -> String {
    format!("### Task fix-{n}: Fix {n}\n**State:** pending\n\nDo fix {n}.\n")
}

/// A directory plan `# Rhei: Fix` whose `tasks/` holds `files`; returns
/// (dir, workspace, machine).
fn fix_plan(prefix: &str, files: &[(&str, String)]) -> (TestDir, PathBuf, PathBuf) {
    let dir = unique_temp_dir(prefix);
    let ws = dir.join("fix");
    fs::create_dir_all(ws.join("tasks")).expect("create plan dirs");
    fs::write(ws.join("index.rhei.md"), "# Rhei: Fix\n").expect("write index");
    for (name, content) in files {
        fs::write(ws.join("tasks").join(name), content).expect("write task file");
    }
    let machine = write_fixture_file(&ws, "states.yaml", FIX_MACHINE);
    (dir, ws, machine)
}

fn run_parallel_3(ws: &Path, machine: &Path) -> CliRun {
    let result = run_cli("run", ws, machine, &["--parallel", "3", "--until-idle", "--json"]);
    assert_success(&result);
    result
}

fn records(jsonl: &str, what: &str) -> Vec<Value> {
    jsonl
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("{what}: {e}: {line}")))
        .collect()
}

fn events_jsonl(ws: &Path) -> Vec<Value> {
    let path = ws.join("runtime").join("events.jsonl");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    records(&text, "runtime/events.jsonl")
}

/// The `parallel` `run_started` reports, and every warn-level `message` text
/// that comes after it, in order.
fn after_run_started(events: &[Value], what: &str) -> (u64, Vec<String>) {
    let start = events
        .iter()
        .position(|e| e["event"] == "run_started")
        .unwrap_or_else(|| panic!("{what} has no run_started: {events:#?}"));
    let parallel = events[start]["parallel"].as_u64().expect("run_started.parallel");
    let warnings = events[start + 1..]
        .iter()
        .filter(|e| e["event"] == "message" && e["level"] == "warn")
        .filter_map(|e| e["text"].as_str().map(str::to_string))
        .collect();
    (parallel, warnings)
}

fn mode_line(ws: &Path) -> String {
    let path = ws.join("runtime").join("run-report.md");
    let report = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    report
        .lines()
        .find(|line| line.starts_with("Mode:"))
        .unwrap_or_else(|| panic!("the report has no Mode: line:\n{report}"))
        .to_string()
}

fn names_file(text: &str, relative: &str) -> bool {
    text.contains(relative) || text.contains(&relative.replace('/', "\\"))
}

/// The issue's run: every ticket in `tasks/01-fix.md`, `--parallel 3`. The run
/// still falls back to parallel 1, and now the `--json` stream and
/// `runtime/events.jsonl` each carry one warn-level `message` naming the
/// fallback after `run_started`, and the report's `Mode:` line says what was
/// asked for and why it was lowered. §FS-rhei-run.2.5 §FS-rhei-run-report.2
#[cfg(unix)]
#[test]
#[ignore = "red until #852: the fallback is only eprintln!ed, so --json, events.jsonl and the \
            report's Mode: line never name it; implement removes this"]
fn run_parallel_fallback_is_recorded_in_json_events_and_report() {
    let all_in_one = format!("{}\n{}\n{}", ticket(1), ticket(2), ticket(3));
    let (_dir, ws, machine) = fix_plan("run-852-fallback", &[("01-fix.md", all_in_one)]);
    let result = run_parallel_3(&ws, &machine);

    for (what, events) in [
        ("the --json stream", records(&result.stdout, "--json stdout")),
        ("runtime/events.jsonl", events_jsonl(&ws)),
    ] {
        let (parallel, warnings) = after_run_started(&events, what);
        assert_eq!(parallel, 1, "{what}: the run still falls back to sequential");
        let fallback: Vec<_> = warnings.iter().filter(|w| w.contains(FALLBACK)).collect();
        assert_eq!(
            fallback.len(),
            1,
            "{what} must carry one warn-level message naming the fallback after run_started; \
             warnings: {warnings:#?}\nstderr:\n{}",
            result.stderr
        );
    }

    let mode = mode_line(&ws);
    assert!(
        mode.starts_with("Mode: agent · parallel 1 (asked for 3; ")
            && names_file(&mode, "tasks/01-fix.md"),
        "the Mode: line must say what was asked for and name the shared file: {mode:?}"
    );
}

/// Two of three tickets share `tasks/01-fix.md`: the run keeps `--parallel 3`
/// and its shared-file warning is a warn-level `message` in both streams too.
/// Nothing was lowered, so the `Mode:` line stays bare. §FS-rhei-run.2.5
#[cfg(unix)]
#[test]
#[ignore = "red until #852: the shared-file warning is only eprintln!ed, so --json and \
            events.jsonl never name it; implement removes this"]
fn run_parallel_shared_file_warning_is_recorded_in_json_and_events() {
    let shared = format!("{}\n{}", ticket(1), ticket(2));
    let (_dir, ws, machine) =
        fix_plan("run-852-shared", &[("01-fix.md", shared), ("02-fix.md", ticket(3))]);
    let result = run_parallel_3(&ws, &machine);

    for (what, events) in [
        ("the --json stream", records(&result.stdout, "--json stdout")),
        ("runtime/events.jsonl", events_jsonl(&ws)),
    ] {
        let (parallel, warnings) = after_run_started(&events, what);
        assert_eq!(parallel, 3, "{what}: a shared file keeps the parallelism asked for");
        let shared: Vec<_> =
            warnings.iter().filter(|w| w.contains(SHARED) && names_file(w, "01-fix.md")).collect();
        assert_eq!(
            shared.len(),
            1,
            "{what} must carry one warn-level message naming the shared file; \
             warnings: {warnings:#?}\nstderr:\n{}",
            result.stderr
        );
        assert!(!warnings.iter().any(|w| w.contains(FALLBACK)), "{what}: {warnings:#?}");
    }
    assert_eq!(mode_line(&ws), "Mode: agent · parallel 3");
}

/// The control: one file per ticket runs at `parallel 3` with no layout
/// warning in either stream and a bare `Mode:` line. §FS-rhei-run-report.2
#[cfg(unix)]
#[test]
fn run_parallel_split_plan_records_no_layout_warning() {
    let (_dir, ws, machine) = fix_plan(
        "run-852-split",
        &[("01-fix.md", ticket(1)), ("02-fix.md", ticket(2)), ("03-fix.md", ticket(3))],
    );
    let result = run_parallel_3(&ws, &machine);

    for (what, events) in [
        ("the --json stream", records(&result.stdout, "--json stdout")),
        ("runtime/events.jsonl", events_jsonl(&ws)),
    ] {
        let (parallel, warnings) = after_run_started(&events, what);
        assert_eq!(parallel, 3, "{what}");
        assert!(
            !warnings.iter().any(|w| w.contains(FALLBACK) || w.contains(SHARED)),
            "{what} must name no layout warning: {warnings:#?}"
        );
    }
    assert_eq!(mode_line(&ws), "Mode: agent · parallel 3");
}
