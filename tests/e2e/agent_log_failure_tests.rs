//! The control for the refused-log scenarios: with storage that accepts every
//! write, the same agent's log carries every line and no annotation.
//! §FS-rhei-agent-log-failure.5 §REQ-cross-platform.4

use super::agent_log_failure_support::{Fixture, Scenario, GAP, NOTE};

fn healthy(parallel: bool) {
    let fixture =
        Fixture::new(Scenario { parallel, first: "stdout", fault: false, code: 0, output: true });
    let out = fixture.run();
    let all = out.describe();
    assert!(out.run.status.success() && fixture.state() == "done", "{all}");
    assert!(!out.journal.contains("write failed"), "{all}");
    assert!(!out.log.contains(GAP) && !out.log.contains(NOTE), "a log that lost nothing\n{all}");
    for stream in ["stdout", "stderr"] {
        assert!(out.log.contains(&format!("{stream}: before the fault\n")), "{all}");
        for n in 1..=3 {
            assert!(out.log.contains(&format!("{stream}: after the fault line {n:02}\n")), "{all}");
        }
    }
    assert!(out.log.contains("\n=== exit ===\ncode: 0\n"), "{all}");
}

#[test]
fn sequential_healthy_log_carries_no_annotation() {
    healthy(false);
}

#[test]
fn parallel_healthy_log_carries_no_annotation() {
    healthy(true);
}
