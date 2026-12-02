//! A transient refusal of an agent log's writes costs the log alone: the agent
//! keeps its pipes, the run warns once while it works, the log marks the gap,
//! and the invocation is judged by its exit and its output.
//! Linux-only because the refusal is an LD_PRELOAD shim. §REQ-cross-platform.4
//! §FS-rhei-agent-log-failure §FS-rhei-agents.8.5

use super::agent_log_failure_support::{Fixture, Outcome, Scenario, GAP, NOTE};
use super::*;

/// Runs `fixture` with the shim preloaded, so storage refuses its log's writes
/// while the agent holds the window open.
fn run_with_fault(fixture: &Fixture) -> Outcome {
    let shim = fixture.dir.join("agent-log-failures.so");
    let compiled = std::process::Command::new("cc")
        .args(["-shared", "-fPIC", "-O1", "-o"])
        .arg(&shim)
        .arg(fixture_path("agent-log-failures.c"))
        .arg("-ldl")
        .output()
        .expect("the Linux fault fixture requires cc");
    assert!(compiled.status.success(), "{}", stderr(&compiled));
    let mut command = fixture.command();
    command.env("LD_PRELOAD", &shim).env("LOG_FAULT_ROOT", &fixture.dir);
    let outcome = fixture.finish(command);
    // Storage cut one write short and refused a write for each stream's line:
    // the fault fired, whatever the run says about it.
    assert!(
        outcome.hits.starts_with("partial\n") && outcome.hits.matches("enospc\n").count() >= 2,
        "the fixture must cut a log write short and refuse one for each stream\n{}",
        outcome.describe()
    );
    outcome
}

/// The warning records about this log in the run's event log. §FS-rhei-agent-log-failure.3
fn warnings(fixture: &Fixture) -> Vec<(usize, String)> {
    fixture
        .events()
        .iter()
        .enumerate()
        .filter(|(_, e)| e["event"] == "message" && e["level"] == "warn")
        .filter_map(|(at, e)| e["text"].as_str().map(|text| (at, text.to_owned())))
        .filter(|(_, text)| text.contains("task-plan.1-work.log"))
        .collect()
}

fn survives(parallel: bool, first: &'static str) {
    let fixture = Fixture::new(Scenario { parallel, first, fault: true, code: 0, output: true });
    let out = run_with_fault(&fixture);
    let all = out.describe();

    // Judged by its exit and its output, as with a complete log. §FS-rhei-agent-log-failure.6
    assert!(
        out.run.status.success() && fixture.state() == "done",
        "a failed log write must cost the log alone: the agent exited 0 with its output \
         written, so the ticket must reach done (it is in {})\n{all}",
        fixture.state()
    );
    // The pipes stayed open under the agent. §FS-rhei-agent-log-failure.2
    assert!(!out.journal.contains("write failed"), "the agent's pipes must stay open\n{all}");

    // One warning, while the agent was still running. §FS-rhei-agent-log-failure.3
    assert!(
        out.journal.contains("saw the warning while the fault was active"),
        "the warning must come while the agent works, not after it exits\n{all}"
    );
    let warnings = warnings(&fixture);
    assert_eq!(warnings.len(), 1, "one warning per invocation: {warnings:#?}\n{all}");
    let (at, warning) = &warnings[0];
    for named in
        ["plan.1", &fixture.log().display().to_string(), "No space left on device (os error 28)"]
    {
        assert!(warning.contains(named), "the warning must name {named:?}: {warning}\n{all}");
    }
    let released = fixture.events().iter().position(|e| e["event"] == "slot_released");
    assert!(released.is_some_and(|released| *at < released), "warned after the slot\n{all}");

    // The spawn record and the end record are written. §FS-rhei-agent-log-failure.6
    let record = fixture.spawn_record().unwrap_or_else(|| panic!("no spawn record\n{all}"));
    assert_eq!((record["code"].as_i64(), record["ending"].as_str()), (Some(0), Some("exited")));
    let end = fixture.end_record().unwrap_or_else(|| panic!("no evidence end record\n{all}"));
    assert_eq!(end["exit_code"], 0, "{end:#?}");
    let bytes = fs::metadata(fixture.log()).unwrap().len();
    assert_eq!(end["log"]["bytes"], bytes, "the end record hashes the log as it is: {end:#?}");

    assert_log_marks_the_gap(&out.log, first, &all);
}

/// The log: what came before, the line the refusal cut short ended, the gap
/// marker, what resumed, the incomplete-log note, the footer.
/// §FS-rhei-agent-log-failure.4 §FS-rhei-agent-log-failure.5
fn assert_log_marks_the_gap(log: &str, first: &str, all: &str) {
    let lines: Vec<&str> = log.lines().collect();
    let at = |line: &str| lines.iter().position(|l| *l == line);
    let count = |line: &str| lines.iter().filter(|l| **l == line).count();
    assert_eq!((count(GAP), count(NOTE)), (1, 1), "one gap marker and one note\n{all}");
    let gap = at(GAP).unwrap();
    let cut_line = format!("{first}: during the fault {}", ".".repeat(40));
    let cut = lines[gap - 1];
    assert!(
        !cut.is_empty() && cut.len() < cut_line.len() && cut_line.starts_with(cut),
        "the line the refusal cut short must be ended before the marker\n{all}"
    );
    // Lost lines are not kept to be written later. §FS-rhei-agent-log-failure.1
    assert!(
        !lines.iter().any(|l| l.ends_with(&format!("during the fault {}", ".".repeat(40)))),
        "a line read while storage refused it must not reach the log later\n{all}"
    );
    for stream in ["stdout", "stderr"] {
        let before = at(&format!("{stream}: before the fault"));
        assert!(before.is_some_and(|b| b < gap), "{stream} before the gap\n{all}");
        for n in 1..=3 {
            let after = at(&format!("{stream}: after the fault line {n:02}"));
            assert!(after.is_some_and(|a| gap < a && a < at(NOTE).unwrap()), "resumed\n{all}");
        }
    }
    let exit = at("=== exit ===").unwrap_or_else(|| panic!("no exit footer\n{all}"));
    assert!(at(NOTE).unwrap() < exit, "the note opens the footer\n{all}");
    assert_eq!(lines.get(exit + 1), Some(&"code: 0"), "{all}");
}

macro_rules! survives {
    ($name:ident, $parallel:expr, $first:expr) => {
        #[test]
        #[ignore = "red until #780: a failed log write ends the reader, closes the agent's pipe and \
                    discards its exit and output; implement removes this"]
        fn $name() {
            survives($parallel, $first);
        }
    };
}

survives!(sequential_stdout_log_refusal_costs_the_log_alone, false, "stdout");
survives!(sequential_stderr_log_refusal_costs_the_log_alone, false, "stderr");
survives!(parallel_stdout_log_refusal_costs_the_log_alone, true, "stdout");
survives!(parallel_stderr_log_refusal_costs_the_log_alone, true, "stderr");

/// A refusal changes nothing a run judges: the same scenario, with and without
/// it, ends in the same place with the same spawn record. §FS-rhei-agent-log-failure.6
fn judged_as_without_the_fault(parallel: bool, code: i32, output: bool) {
    let scenario = Scenario { parallel, first: "stdout", fault: false, code, output };
    let healthy = Fixture::new(scenario);
    let healthy_run = healthy.run();
    let faulted = Fixture::new(Scenario { fault: true, ..scenario });
    let faulted_run = run_with_fault(&faulted);
    assert_eq!(
        faulted.judgment(&faulted_run),
        healthy.judgment(&healthy_run),
        "with the refusal (left) as without it (right)\n=== with the refusal\n{}\n\
         === without it\n{}",
        faulted_run.describe(),
        healthy_run.describe()
    );
}

macro_rules! judged_alike {
    ($name:ident, $parallel:expr, $code:expr, $output:expr) => {
        #[test]
        #[ignore = "red until #780: a failed log write discards the invocation's spawn record and \
                    verdict, so even a failure is not judged; implement removes this"]
        fn $name() {
            judged_as_without_the_fault($parallel, $code, $output);
        }
    };
}

judged_alike!(sequential_nonzero_exit_is_judged_alike_under_a_log_refusal, false, 3, true);
judged_alike!(parallel_nonzero_exit_is_judged_alike_under_a_log_refusal, true, 3, true);
judged_alike!(sequential_missing_output_is_judged_alike_under_a_log_refusal, false, 0, false);
judged_alike!(parallel_missing_output_is_judged_alike_under_a_log_refusal, true, 0, false);
