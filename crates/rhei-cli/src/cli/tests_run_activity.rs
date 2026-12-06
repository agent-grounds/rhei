// What a live run publishes about its own activity: which phase a reading
// classifies, which tickets get a wait row, how the listing words a row, and
// how the descriptor carries, clears and prefers its activity.

// §FS-rhei-run-headless.2.1 §FS-rhei-run-headless.2.2 §FS-rhei-run-headless.6.3

mod run_activity_tests {
    use super::run_descriptor_tests::{descriptor, workspace, IsolatedRegistry};
    use super::*;

    include!("tests_run_activity_clock_boundary.rs");

    const HOLD_MACHINE: &str = r#"name: hold
version: 1
states:
  holding:
    initial: true
    program:
      command: "true"
    poll:
      interval: 30m
      max_attempts: 5
      waiting_on: a release tag
  backoff:
    program:
      command: "true"
    poll:
      interval: 30m
      max_attempts: 5
  approval:
    gating: true
  work:
    program:
      command: "true"
  done:
    final: true
transitions:
  - from: holding
    to: holding
    exit_code: 75
  - from: holding
    to: done
  - from: backoff
    to: backoff
    exit_code: 75
  - from: backoff
    to: done
  - from: approval
    to: done
  - from: work
    to: done
"#;

    /// `plan`'s tasks read under the hold machine, each `(task, state, at)` in
    /// `deadlines` carrying a persisted next attempt `at` seconds from the returned
    /// setup instant, retained for exact expectations. §FS-rhei-run-headless.2.2
    fn observe(plan: &str, deadlines: &[(&str, &str, u64)], busy: bool) -> (RunActivity, u64) {
        let dir = tempfile::tempdir().expect("tmpdir");
        let (root, runtime) = (dir.path(), dir.path().join("runtime"));
        let machine = rhei_validator::StateMachine::from_yaml_str(HOLD_MACHINE).expect("machine");
        let machines = rhei_validator::MachineSet::single(machine);
        let mut rhei = rhei_core::parse(plan).expect("plan");
        let now = current_unix_secs();
        for (task, state, at) in deadlines {
            rhei.metadata = Some(set_poll_next_attempt_metadata(
                rhei.metadata.as_ref(),
                &parse_task_id(task),
                state,
                now + at,
                1,
            ));
        }
        let spawns = SpawnSiteRoots::plan_only(root, &runtime);
        let activity = observe_run_activity(&rhei, &machines, &None, &spawns, busy);
        clock_boundary_tests::after_observe();
        (activity, now)
    }

    fn plan(tasks: &[(&str, &str)]) -> String {
        let body = tasks.iter().fold(String::new(), |mut body, (id, rest)| {
            body.push_str(&format!("### Task {id}: Ticket {id}\n{rest}\n\n"));
            body
        });
        format!("# Rhei: Hold\n\n## Tasks\n\n{body}")
    }

    /// Format an expectation from the fixture's setup instant. §FS-rhei-run-headless.2.2
    fn at(now: u64, offset: u64) -> String {
        epoch_rfc3339(now + offset)
    }

    fn row(task: &str, state: &str, kind: WaitKind, label: Option<&str>, next: Option<String>) -> WaitRow {
        WaitRow {
            task_id: task.to_string(),
            state: state.to_string(),
            kind,
            waiting_on: label.map(str::to_string),
            next_attempt_at: next,
        }
    }

    /// A run whose only open ticket stands at a gate waits on it, with no
    /// invented retry time. §FS-rhei-run-headless.2.2
    #[test]
    fn a_gate_only_run_is_waiting_with_a_gate_row() {
        let (activity, _) = observe(&plan(&[("1", "**State:** approval")]), &[], false);
        assert_eq!(activity.phase, Some(RunPhase::Waiting));
        assert!(activity.activity_observed_at.is_some(), "a classified phase is stamped");
        assert_eq!(activity.waits, vec![row("1", "approval", WaitKind::Gate, None, None)]);
        assert_eq!(activity.listing_lines(), vec!["1 approval: gate; no timed retry"]);
    }

    /// A gate and a labelled poll: both rows, in plan order, and the run's next
    /// attempt is the poll's persisted one. §FS-rhei-run-headless.6.3
    #[test]
    fn a_gate_beside_a_poll_is_waiting_with_both_rows_in_plan_order() {
        let (activity, now) = observe(
            &plan(&[("1", "**State:** holding"), ("2", "**State:** approval")]),
            &[("1", "holding", 600)],
            false,
        );
        assert_eq!(activity.phase, Some(RunPhase::Waiting));
        let poll = row("1", "holding", WaitKind::Poll, Some("a release tag"), Some(at(now, 600)));
        assert_eq!(activity.waits, vec![poll, row("2", "approval", WaitKind::Gate, None, None)]);
        assert_eq!(
            activity.listing_lines(),
            vec![
                format!("next attempt {}", at(now, 600)),
                format!("1 holding: waiting on a release tag; next attempt {}", at(now, 600)),
                "2 approval: gate; no timed retry".to_string(),
            ]
        );
    }

    /// Ready or executing work forces `active`, and what waits beside it still
    /// has its row. §FS-rhei-run-headless.2.1
    #[test]
    fn work_beside_a_wait_is_active_and_still_lists_the_wait() {
        let (activity, now) = observe(
            &plan(&[("1", "**State:** work"), ("2", "**State:** holding")]),
            &[("2", "holding", 600)],
            true,
        );
        assert_eq!(activity.phase, Some(RunPhase::Active));
        let poll = row("2", "holding", WaitKind::Poll, Some("a release tag"), Some(at(now, 600)));
        assert_eq!(activity.waits, vec![poll]);
    }

    /// A ticket that waits only behind another's gate is no row of its own: the
    /// row is the source. §FS-rhei-run-headless.2.2
    #[test]
    fn a_dependent_of_a_gated_ticket_gets_no_row() {
        let (activity, _) = observe(
            &plan(&[("1", "**State:** approval"), ("2", "**State:** work\n**Prior:** Task 1")]),
            &[],
            false,
        );
        assert_eq!(activity.phase, Some(RunPhase::Waiting));
        assert_eq!(activity.waits, vec![row("1", "approval", WaitKind::Gate, None, None)]);
    }

    /// A poll that declares no label says `poll backoff`, and with several
    /// polls the run's next attempt is the earliest. §FS-rhei-run-headless.6.3
    #[test]
    fn an_unlabelled_poll_reads_poll_backoff_and_the_earliest_deadline_leads() {
        let (activity, now) = observe(
            &plan(&[("1", "**State:** backoff"), ("2", "**State:** holding")]),
            &[("1", "backoff", 900), ("2", "holding", 300)],
            false,
        );
        assert_eq!(activity.phase, Some(RunPhase::Waiting));
        let lines = activity.listing_lines();
        assert_eq!(lines[0], format!("next attempt {}", at(now, 300)));
        assert_eq!(lines[1], format!("1 backoff: poll backoff; next attempt {}", at(now, 900)));
    }

    /// Nothing open, or something other than a gate or a poll holding the open
    /// work, is no classified phase at all. §FS-rhei-run-headless.2.1
    #[test]
    fn no_open_work_or_an_unclassified_blocker_has_no_phase() {
        let (finished, _) = observe(&plan(&[("1", "**State:** done")]), &[], false);
        assert_eq!(finished, RunActivity::default());
        let (claimed, _) = observe(&plan(&[("1", "**State:** work\n**Assignee:** someone")]), &[], false);
        assert_eq!((claimed.phase, claimed.activity_observed_at), (None, None));
    }

    /// A descriptor written before the fields existed decodes to `null`, `null`,
    /// `[]`, and a new one always carries all three. §FS-rhei-run-headless.2.1
    #[test]
    fn a_legacy_descriptor_decodes_to_no_activity_and_a_new_one_writes_all_three() {
        let ws = workspace();
        let mut value = serde_json::to_value(descriptor("1e9acy", &ws.path, "2026-08-22T14:03:22Z"))
            .expect("serializes");
        for key in ["phase", "activity_observed_at", "waits"] {
            assert!(value.get(key).is_some(), "a new descriptor always writes `{key}`");
        }
        let object = value.as_object_mut().expect("an object");
        for key in ["phase", "activity_observed_at", "waits"] {
            object.remove(key);
        }
        let legacy: RunDescriptor = serde_json::from_value(value).expect("legacy decodes");
        assert_eq!(legacy.activity, RunActivity::default());
    }

    fn waiting() -> RunActivity {
        RunActivity {
            phase: Some(RunPhase::Waiting),
            activity_observed_at: Some("2026-08-22T14:03:23Z".to_string()),
            waits: vec![row("plan.1", "approval", WaitKind::Gate, None, None)],
        }
    }

    /// The terminal rewrite clears activity in both copies, and the listing
    /// reads `waiting` only for a live run that says so. §FS-rhei-run-headless.2.1
    #[test]
    fn finalizing_clears_activity_in_both_copies() {
        let _registry = IsolatedRegistry::new();
        let ws = workspace();
        let mut live = descriptor("ac71e0", &ws.path, "2026-08-22T14:03:22Z");
        live.activity = waiting();
        assert!(live.summary_line().contains("ac71e0  waiting "), "{}", live.summary_line());
        publish_run_descriptor(&live);
        finalize_run_descriptor(0);
        for path in [run_descriptor_path(&ws.path), run_registry_path("ac71e0").expect("registry")] {
            let read = read_descriptor(&path).expect("finalized");
            assert_eq!(read.activity, RunActivity::default(), "{}", path.display());
            assert!(read.summary_line().contains("finished"), "{}", read.summary_line());
        }
    }

    /// An older registry copy never wins over the workspace descriptor of the
    /// same run; a workspace that names another run lends nothing.
    /// §FS-rhei-run-headless.2.1
    #[test]
    fn the_workspace_activity_of_the_same_run_wins_over_the_registry_copy() {
        let ws = workspace();
        let entry = descriptor("5a1e00", &ws.path, "2026-08-22T14:03:22Z");
        let mut current = entry.clone();
        current.activity = waiting();
        write_descriptor(&run_descriptor_path(&ws.path), &current).expect("workspace copy");
        assert_eq!(with_workspace_activity(entry.clone()).activity, waiting());

        let mut other = current.clone();
        other.id = "0the12".to_string();
        write_descriptor(&run_descriptor_path(&ws.path), &other).expect("another run");
        assert_eq!(with_workspace_activity(entry).activity, RunActivity::default());
    }
}
