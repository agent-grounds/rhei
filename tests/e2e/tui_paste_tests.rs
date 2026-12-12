//! Real terminal-readiness regressions ported from the rhei.148 intake PTY
//! reproducer; synthetic key queues cannot exercise this backlog.
//! §FS-rhei-run-tui.1.5.5 §FS-rhei-run-tui.1.8

use super::*;

fn scenario(name: &str) {
    let dir = unique_temp_dir("rhei-803-paste");
    let driver =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/tui_paste/scenarios.py");
    let output = std::process::Command::new(python_command())
        .arg("-I")
        .arg(driver)
        .arg(rhei_binary())
        .arg(&*dir)
        .arg(name)
        .env("PASTE_FIXTURE_MARGIN", FIXTURE_MARGIN_DURATION.as_secs().to_string())
        .output()
        .expect("start the real PTY driver");
    assert!(
        output.status.success(),
        "PTY scenario {name}: exit {:?}\n{}\n{}",
        output.status.code(),
        stdout(&output),
        raw_stderr(&output)
    );
}

#[test]
fn tui_paste_boundary_enter() {
    scenario("boundary");
}

#[test]
fn tui_paste_several_chunks_enter() {
    scenario("burst");
}

#[test]
fn tui_paste_separate_enter() {
    scenario("enter");
}

#[test]
fn tui_paste_first_ctrl_c() {
    scenario("interrupt");
}

#[test]
fn tui_paste_plain_gate_result() {
    scenario("gate");
}

#[test]
fn tui_paste_finished_screen_ctrl_c() {
    scenario("finished");
}
