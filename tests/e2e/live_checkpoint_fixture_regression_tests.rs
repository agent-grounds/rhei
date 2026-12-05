//! Fixture evidence for live checkpoint rejection. §FS-rhei-run.3
//! Healthy scheduling delays must fit the shared margin. §REQ-cross-platform.8

use super::*;

const HEALTHY_DELAY_SECS: u64 = 7;

// Observe the append and worker lifetime without changing the original fixture's
// rendezvous, hold, timeout, authored graph or rejection assertions.
fn observed_fixture(delayed_worker: &str, fail_supervisor: bool) -> CheckpointFixture {
    assert!(std::time::Duration::from_secs(HEALTHY_DELAY_SECS) < FIXTURE_MARGIN_DURATION);
    let prelude = format!(
        r#"observed_root = pathlib.Path(env('RHEI_ROOT'))
observed_local = env('RHEI_TASK_ID_LOCAL')
events = observed_root / 'runtime' / ('observed-' + observed_local + '.log')
append(events, 'fixture started\n')
original_write, original_result, original_exit = write, result, sys.exit
def write(path, text):
    if observed_local == 'supervisor' and 'Task supervisor.consumer' in text:
        active = ((observed_root / 'runtime' / 'blocker-started').exists()
                  and not (observed_root / 'runtime' / 'blocker-finished').exists())
        original_write(observed_root / 'runtime' / 'append-overlap', str(active))
    original_write(path, text)
def result(text):
    if observed_local == 'blocker':
        original_write(observed_root / 'runtime' / 'blocker-finished', 'finished\n')
    original_result(text)
def observed_exit(code=0):
    append(events, 'sys.exit(' + str(code) + ')\n')
    original_exit(code)
sys.exit = observed_exit
if {fail_supervisor} and observed_local == 'supervisor':
    sys.exit(31)
if observed_local == {delayed_worker:?}:
    if observed_local == 'supervisor':
        deadline = time.monotonic() + {margin}
        while not (observed_root / 'runtime' / 'blocker-started').exists():
            if time.monotonic() >= deadline:
                sys.exit(32)
            time.sleep(0.02)
    append(events, 'begin healthy seven-second startup delay\n')
    time.sleep({HEALTHY_DELAY_SECS})
    append(events, 'end healthy seven-second startup delay\n')
"#,
        margin = FIXTURE_MARGIN_DURATION.as_secs(),
        fail_supervisor = if fail_supervisor { "True" } else { "False" },
    );
    agent_fixture_with_prelude("issue-804-checkpoint-evidence", INVALID_PRIOR, true, &prelude)
}

fn task_text(fixture: &CheckpointFixture) -> String {
    fs::read_to_string(fixture.root.join("tasks/03-supervisor.md")).expect("read supervisor task")
}

fn evidence(fixture: &CheckpointFixture, run: &CliRun) -> String {
    let mut evidence = format!(
        "live exit: {:?}\nstdout:\n{}\nstderr:\n{}\nsupervisor task:\n{}",
        run.status.code(),
        run.stdout,
        run.stderr,
        task_text(fixture)
    );
    for name in [
        "observed-supervisor.log",
        "observed-blocker.log",
        "blocker-started",
        "blocker-finished",
        "append-overlap",
    ] {
        evidence.push_str(&format!(
            "\n{name}: {}",
            fs::read_to_string(fixture.root.join("runtime").join(name))
                .unwrap_or_else(|_| "<absent>".into())
        ));
    }
    evidence
}

fn check_healthy_delay(delayed_worker: &str) {
    let fixture = observed_fixture(delayed_worker, false);
    let run = run_fixture(&fixture, &["--no-tui", "--parallel", "2"]);
    let evidence = evidence(&fixture, &run);
    eprintln!("{evidence}");
    assert!(
        task_text(&fixture).contains(&appended_consumer(INVALID_PRIOR, true)),
        "healthy delayed fixture must author the invalid consumer before fresh validation\n{evidence}"
    );
    assert_eq!(
        fs::read_to_string(fixture.root.join("runtime/append-overlap")).unwrap_or_default(),
        "True",
        "the blocker must still occupy the other slot at the invalid append\n{evidence}"
    );
    assert_invalid_append_is_rejected(&fixture, &run);
}

/// Port the triage reproducer's healthy blocker delay into the real e2e fixture.
/// §FS-rhei-run.3 §FS-rhei-plan-language.3.12.1 §REQ-cross-platform.8
#[test]
#[ignore = "red until #804: delayed blocker reaches authored invalid append; implement removes this"]
fn issue_804_delayed_blocker_reaches_invalid_parallel_append() {
    check_healthy_delay("blocker");
}

/// A healthy supervisor delay must not turn the parallel case into a serial one.
/// §FS-rhei-run.3 §REQ-cross-platform.8
#[test]
#[ignore = "red until #804: blocker holds its slot through healthy delay; implement removes this"]
fn issue_804_delayed_supervisor_retains_parallel_overlap() {
    check_healthy_delay("supervisor");
}

/// Setup failure must retain the live command and authored-task evidence.
/// §FS-rhei-run.3
#[test]
#[ignore = "red until #804: missing append reports setup evidence first; implement removes this"]
fn issue_804_missing_append_reports_live_setup_evidence() {
    let fixture = observed_fixture("", true);
    let run = run_fixture(&fixture, &["--no-tui", "--parallel", "2"]);
    let text = task_text(&fixture);
    assert!(!text.contains("Task supervisor.consumer"), "setup injection must prevent append");
    assert!(run.stderr.contains("agent exited with code 31"), "{}", evidence(&fixture, &run));
    let failure = std::panic::catch_unwind(|| assert_invalid_append_is_rejected(&fixture, &run))
        .expect_err("a missing append must fail the fixture precondition");
    let message = failure
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| failure.downcast_ref::<&str>().copied())
        .expect("assertion panic carries text");
    for expected in [
        "fixture setup failed",
        "exit:",
        "stdout:",
        "stderr:",
        run.stdout.as_str(),
        run.stderr.as_str(),
        text.as_str(),
    ] {
        assert!(message.contains(expected), "missing {expected:?} in setup diagnostic:\n{message}");
    }
    assert!(
        !message.contains("fresh validation must reject"),
        "setup must fail before fresh validation can blame the validator: {message}"
    );
}

/// Check generated bounds, including both fixtures and every winning profile.
/// §FS-rhei-run.3 §REQ-cross-platform.8
#[test]
#[ignore = "red until #804: checkpoint execution bounds use shared margin; implement removes this"]
fn issue_804_checkpoint_execution_bounds_use_shared_margin() {
    let mut wrong = Vec::new();
    for parallel in [false, true] {
        let fixture = agent_fixture("issue-804-checkpoint-bounds", INVALID_PRIOR, parallel);
        let machine: serde_yaml::Value = serde_yaml::from_str(
            &fs::read_to_string(&fixture.machine).expect("read generated checkpoint machine"),
        )
        .expect("parse generated checkpoint machine");
        let settings: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(fixture.root.join(".agent-grounds/rhei/settings.json"))
                .expect("read generated checkpoint settings"),
        )
        .expect("parse generated checkpoint settings");
        let mut bounds = vec![(
            "defaults.agent_timeout".to_owned(),
            settings["defaults"]["agent_timeout"].as_str(),
        )];
        for state in ["supervising", "work", "block"] {
            bounds.push((
                format!("states.{state}.agent_timeout"),
                machine["states"][state]["agent_timeout"].as_str(),
            ));
        }
        let profiles = settings["agents"].as_object().expect("generated agent profiles");
        assert!(!profiles.is_empty(), "exercise effective agent profiles");
        bounds.extend(profiles.iter().map(|(name, profile)| {
            (format!("agents.{name}.timeout"), profile["timeout"].as_str())
        }));
        wrong.extend(bounds.into_iter().filter(|(_, bound)| *bound != Some(FIXTURE_MARGIN)).map(
            |(path, bound)| {
                format!("parallel={parallel}: {path}: expected {FIXTURE_MARGIN}, got {bound:?}")
            },
        ));
    }
    assert!(wrong.is_empty(), "healthy checkpoint execution bounds:\n{}", wrong.join("\n"));
}
