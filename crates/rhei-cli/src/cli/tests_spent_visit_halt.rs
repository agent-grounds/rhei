// A spent visit's halt as data, without a subprocess: the run's memory of the
// records it wrote, the records of the attempt sites no end-to-end scenario
// spends, and the listing's mark as the spawn site's own reading gives it.

// §AR-source-file-size.3 §FS-rhei-run-json.2.1 §FS-rhei-list.4.2

mod spent_visit_halt {
    use super::super::*;

    /// Every event the run's sink is given, in order.
    #[derive(Default)]
    struct Recorded(Mutex<Vec<rhei_tui::RunEvent>>);

    impl rhei_tui::EventSink for Recorded {
        fn emit(&self, event: rhei_tui::RunEvent) {
            self.0.lock().unwrap().push(event);
        }
    }

    impl Recorded {
        fn records(&self) -> Vec<rhei_tui::SpentVisitRecord> {
            let events = self.0.lock().unwrap();
            events
                .iter()
                .filter_map(|event| match event {
                    rhei_tui::RunEvent::SpentVisitHalt { record } => Some(record.clone()),
                    _ => None,
                })
                .collect()
        }

        fn lines(&self) -> Vec<String> {
            let events = self.0.lock().unwrap();
            events
                .iter()
                .filter_map(|event| match event {
                    rhei_tui::RunEvent::Message { text, .. } => Some(text.clone()),
                    _ => None,
                })
                .collect()
        }
    }

    /// A recorder, and the run's sink with its memory around it.
    fn run_sink() -> (Arc<Recorded>, Arc<dyn rhei_tui::EventSink>) {
        let recorded = Arc::new(Recorded::default());
        let sink = SpentVisitsReported::around(recorded.clone());
        (recorded, sink)
    }

    /// `plan.1`'s visit `visit`, spent at `allowance` by the arm `identity`.
    fn halt(visit: u64, identity: Option<&str>, allowance: u64) -> SpentVisit {
        let owed = vec!["delivery (runtime/delivery.md)".to_string()];
        SpentVisit {
            task: "plan.1".to_string(),
            state: "work".to_string(),
            of: InvocationVisit { visit, identity: identity.map(str::to_owned) },
            spent: allowance,
            allowance,
            cause: SpentVisitCause::Attempts {
                hold: SpentVisitHold::Unmet { label: owed.join(", "), owed },
                recovery: HaltRecovery::Visit { configured: 1, checkpoints: None },
            },
        }
    }

    /// The key is the ticket, the visit, the invocation and the allowance: two
    /// arms sharing an allowance each write one, and a later visit writes its own.
    /// §FS-rhei-run-json.2.1
    #[test]
    fn each_arm_and_each_visit_writes_its_own_record_once() {
        let (recorded, sink) = run_sink();
        for _ in 0..2 {
            halt(1, Some("model-a"), 2).emit(&sink);
            halt(1, Some("model-b"), 2).emit(&sink);
            halt(2, Some("model-a"), 2).emit(&sink);
        }
        let keys: Vec<(u64, Option<String>)> =
            recorded.records().into_iter().map(|record| (record.visit, record.identity)).collect();
        let arm = |visit, model: &str| (visit, Some(model.to_string()));
        assert_eq!(keys, vec![arm(1, "model-a"), arm(1, "model-b"), arm(2, "model-a")]);
        assert_eq!(recorded.lines().len(), 6, "the memory holds back records, never a line");
    }

    /// The end of a deadline wait that lets the stall back in prints its line
    /// again and writes no second record. §FS-rhei-run.3.6.1 §FS-rhei-run-json.2.1
    #[test]
    fn a_deadline_re_entry_prints_its_line_again_and_writes_no_second_record() {
        let (recorded, sink) = run_sink();
        halt(1, None, 1).emit(&sink);
        halt(1, None, 1).emit(&sink);
        assert_eq!(recorded.records().len(), 1, "one record per key in a run");
        assert_eq!(recorded.lines(), vec![halt(1, None, 1).line(); 2]);
    }

    /// A `rhei retry` given while the run is live, whose attempts are spent as
    /// well, writes a second record at the larger allowance, once.
    /// §FS-rhei-inflight-refill.5.2 §FS-rhei-run-json.2.1
    #[test]
    fn a_grant_mid_run_writes_a_second_record_with_the_larger_allowance() {
        let (recorded, sink) = run_sink();
        halt(1, None, 1).emit(&sink);
        halt(1, None, 2).emit(&sink);
        halt(1, None, 2).emit(&sink);
        let allowances: Vec<u64> =
            recorded.records().into_iter().map(|record| record.allowance).collect();
        assert_eq!(allowances, vec![1, 2]);
    }

    /// A halt printed again with no launch of its visit in between writes no
    /// second record, whatever else launched: another arm of the visit, a later
    /// visit, another ticket. §FS-rhei-run-json.2.1 §FS-rhei-run.3.6.1
    #[test]
    fn a_reprint_with_no_launch_of_its_visit_between_writes_one_record() {
        let (recorded, sink) = run_sink();
        halt(1, Some("model-a"), 1).emit(&sink);
        sink.visit_launched("plan.1", 1, Some("model-b"));
        sink.visit_launched("plan.1", 1, None);
        sink.visit_launched("plan.1", 2, Some("model-a"));
        sink.visit_launched("plan.2", 1, Some("model-a"));
        halt(1, Some("model-a"), 1).emit(&sink);
        assert_eq!(recorded.records().len(), 1, "a reprint is not a spending");
        assert_eq!(recorded.lines().len(), 2, "the line is printed each time");
    }

    /// A visit spawned again since its record, as a `--task` reset inside the
    /// run lets it be, is spent anew: its next halt writes a second record
    /// under the same key, and a reprint after that still writes none.
    /// §FS-rhei-run-json.2.1 §FS-rhei-reset.2.5.3
    #[test]
    fn a_launch_of_the_visit_between_two_halts_writes_a_second_record() {
        let (recorded, sink) = run_sink();
        halt(1, Some("model-a"), 1).emit(&sink);
        halt(1, Some("model-b"), 1).emit(&sink);
        sink.visit_launched("plan.1", 1, Some("model-a"));
        for _ in 0..2 {
            halt(1, Some("model-a"), 1).emit(&sink);
            halt(1, Some("model-b"), 1).emit(&sink);
        }
        let keys: Vec<(u64, Option<String>, u64)> = recorded
            .records()
            .into_iter()
            .map(|record| (record.visit, record.identity, record.allowance))
            .collect();
        let arm = |model: &str| (1, Some(model.to_string()), 1);
        assert_eq!(keys, vec![arm("model-a"), arm("model-b"), arm("model-a")]);
    }

    /// The line and its record are one emission, the record right after it.
    /// §FS-rhei-run-json.2.1
    #[test]
    fn the_record_follows_its_line_in_one_emission() {
        let (recorded, sink) = run_sink();
        halt(1, None, 1).emit(&sink);
        let events = recorded.0.lock().unwrap();
        assert!(
            matches!(
                events.as_slice(),
                [
                    rhei_tui::RunEvent::Message { level: rhei_tui::MessageLevel::Warn, .. },
                    rhei_tui::RunEvent::SpentVisitHalt { .. }
                ]
            ),
            "{events:?}"
        );
    }

    /// The revert of a visit's last attempt, as `announce_worker_revert` holds it.
    fn revert(recovery: HaltRecovery) -> WorkerRevert {
        WorkerRevert {
            task_id: "plan.1".to_string(),
            state: "work".to_string(),
            location: "plan.rhei.md:4".to_string(),
            message: "broken".to_string(),
            reverted_display: "runtime/reverted.md".to_string(),
            charged: 1,
            attempt_charged: true,
            budget: AttemptBudget::Visit(1),
            recovery,
            of: InvocationVisit { visit: 1, identity: None },
            put_back: None,
        }
    }

    /// A last attempt whose edit was reverted met nothing and owes no file, so
    /// its record's `owed` is empty while its line names the reverted plan.
    /// §FS-rhei-run.3.7.4 §FS-rhei-run-json.2.1
    #[test]
    fn a_reverted_last_attempt_records_that_it_owes_no_file() {
        let halt = revert(HaltRecovery::Visit { configured: 1, checkpoints: None }).spent_visit(1);
        let record = halt.record().expect("a visit's revert names `rhei retry`");
        assert_eq!(
            (record.reason_code.as_str(), record.hold.as_str(), record.owed.len()),
            ("attempts_spent", "unmet", 0)
        );
        assert_eq!((record.spent, record.allowance), (1, 1));
        assert!(halt.line().contains(REVERTED_EDIT_OWED), "{}", halt.line());
        let (recorded, sink) = run_sink();
        halt.emit(&sink);
        assert_eq!(recorded.records(), vec![record]);
    }

    /// A poll whose reverted attempts spent `poll.max_attempts` names no retry,
    /// so its halt has a line and no record. §FS-rhei-run.3.7.4 §FS-rhei-retry.2
    #[test]
    fn a_reverted_poll_attempt_writes_its_line_and_no_record() {
        let (recorded, sink) = run_sink();
        revert(HaltRecovery::Poll).spent_visit(1).emit(&sink);
        assert_eq!((recorded.lines().len(), recorded.records().len()), (1, 0));
    }

    /// The outlook a charged provider unavailability halts on, after the
    /// visit's last attempt: its line, then its record, owing what the stall
    /// names. With attempts left it prints only the line.
    /// §FS-rhei-agents.2.5 §FS-rhei-run-json.2.1
    #[test]
    fn a_charged_provider_unavailability_writes_its_record_after_its_line() {
        let plan = spawn_plan_for_test(Path::new("runtime/task-plan.1-work.log"));
        let owed = vec!["delivery (runtime/delivery.md)".to_string()];
        let (recorded, sink) = run_sink();
        plan.retry_outlook(AttemptBudget::Visit(2)).emit_halt("plan.1", "work", &owed, &sink);
        assert_eq!((recorded.lines().len(), recorded.records().len()), (1, 0), "attempts left");

        let (recorded, sink) = run_sink();
        let outlook = plan.retry_outlook(AttemptBudget::Visit(1));
        assert!(outlook.is_spent());
        outlook.emit_halt("plan.1", "work", &owed, &sink);
        let events = recorded.0.lock().unwrap();
        let [rhei_tui::RunEvent::Message { text, .. }, rhei_tui::RunEvent::SpentVisitHalt { record }] =
            events.as_slice()
        else {
            panic!("the line, then its record: {events:?}");
        };
        assert!(text.contains("1 attempts spent on this visit"), "{text}");
        assert_eq!((record.spent, record.allowance, &record.owed), (1, 1, &owed));
        assert_eq!(record.remedy, "rhei retry plan.1");
        let settled = outlook.clone().settled().spent_visit("plan.1", "work", &owed);
        assert!(settled.and_then(|halt| halt.record()).is_some_and(|record| record.owed.is_empty()));
    }

    /// An agent state spent by one attempt, and a ticket no run has touched.
    const LISTED: &str = r#"name: spent-listing
version: 1
states:
  work:
    initial: true
    agent: mock
    attempts: 1
    outputs:
      - { name: delivery, path: "runtime/exports/{task_id}/delivery.md" }
  done: { final: true }
transitions:
  - { from: work, to: done }
"#;

    /// A plan of two tickets in `work`, read as `rhei list` reads it, with one
    /// configured agent and nothing else.
    struct Listing {
        dir: tempfile::TempDir,
        machines: ExecutionMachines,
        settings: RheiSettings,
        rhei: rhei_core::ast::Rhei,
    }

    impl Listing {
        fn new(gating: bool) -> Self {
            let dir = tempfile::tempdir().expect("tmpdir");
            let mut machine = rhei_validator::StateMachine::from_yaml_str(LISTED).expect("machine");
            // Set past validation: an agent the state was given before a gate.
            machine.states.get_mut("work").expect("work").gating = gating;
            let machines = ExecutionMachines {
                set: rhei_validator::MachineSet::single(machine),
                default_callbacks: CallbackPaths {
                    plan_path: PathBuf::new(),
                    state_machine_path: None,
                    working_dir: PathBuf::new(),
                },
                per_rhei_callbacks: BTreeMap::new(),
                member_local_runtimes: BTreeSet::new(),
                state_machine_override: None,
                reset: ResetOffer::new(&dir.path().join("plan.rhei.md")),
            };
            let settings = serde_json::from_str(r#"{"agents":{"mock":{"command":["unused"]}}}"#)
                .expect("settings");
            let plan = "# Rhei: Listing\n\n## Tasks\n\n### Task 1: Spent\n**State:** work\n\n\
                        ### Task 2: Fresh\n**State:** work\n";
            let mut rhei = rhei_core::parse(plan).expect("plan");
            rhei.tasks[0].id = parse_task_id("plan.1");
            rhei.tasks[1].id = parse_task_id("plan.2");
            Self { dir, machines, settings, rhei }
        }

        /// Record one charged attempt of `plan.1`'s first visit, under the log
        /// name `identity` gives it, as the run would after its exit.
        fn spend(&self, identity: Option<&str>) {
            let root = self.dir.path();
            let machine = &self.machines.set.default;
            let reset = ResetOffer::new(&root.join("plan.rhei.md"));
            let runtime = root.join("runtime");
            let (plan, _) =
                plan_named_spawn(machine, root, &runtime, "plan.1", "work", 1, identity, &reset)
                    .expect("plan");
            plan.record_spawn(SpawnEnding {
                task_id: "plan.1",
                state_name: "work",
                kind: "agent",
                worker: "mock",
                started: "2026-12-05T10:00:00Z",
                ended: "2026-12-05T10:00:01Z",
                duration: "1s",
                code: Some(0),
                ending: "exited",
            });
        }

        /// The marks of the rows at `printed`, as the listing asks for them.
        fn marks(&self, printed: &[usize]) -> Vec<(String, String)> {
            let root = self.dir.path();
            let runtime = root.join("runtime");
            let spawns = SpawnSiteRoots {
                machines: &self.machines,
                settings: Some(&self.settings),
                ..SpawnSiteRoots::plan_only(root, &runtime)
            };
            let rows = printed.iter().map(|at| &self.rhei.tasks[*at]);
            let mut marks: Vec<(String, String)> = spent_visit_marks_in(&self.rhei, &spawns, rows)
                .into_iter()
                .map(|(id, remedy)| (id.to_string(), remedy))
                .collect();
            marks.sort();
            marks
        }
    }

    fn retry(id: &str) -> (String, String) {
        (id.to_string(), format!("rhei retry {id}"))
    }

    /// A spent visit is marked with the retry its halt names, and a ticket no
    /// attempt has spent is not. §FS-rhei-list.4.2
    #[test]
    fn a_spent_visit_is_marked_with_the_retry_its_halt_names() {
        let listing = Listing::new(false);
        assert!(listing.marks(&[0, 1]).is_empty(), "no spawn record, no mark");
        listing.spend(None);
        assert_eq!(listing.marks(&[0, 1]), vec![retry("plan.1")]);
    }

    /// Only the rows the listing prints are read: one left out by a filter or
    /// `--limit` is not asked about. §FS-rhei-list.4.2
    #[test]
    fn only_the_printed_rows_are_read() {
        let listing = Listing::new(false);
        listing.spend(None);
        assert!(listing.marks(&[1]).is_empty(), "plan.1 was not printed");
        assert_eq!(listing.marks(&[0]), vec![retry("plan.1")]);
    }

    /// A gating row waits on a person, never on `rhei retry`, whatever records
    /// its state holds. §FS-rhei-list.4.2
    #[test]
    fn a_gating_row_is_never_marked() {
        let listing = Listing::new(true);
        listing.spend(None);
        assert!(listing.marks(&[0, 1]).is_empty());
    }

    /// A run started with a target or model override records its visit under a
    /// name a reading with default options does not find, so it is not marked.
    /// §FS-rhei-list.4.2 §FS-rhei-agents.8.1
    #[test]
    fn a_visit_recorded_under_an_override_name_is_not_marked() {
        let listing = Listing::new(false);
        listing.spend(Some("override-model"));
        assert!(listing.marks(&[0, 1]).is_empty());
    }

    /// Settings the listing cannot read mean no mark, and no error: the rows are
    /// printed as they would be without the field. §FS-rhei-list.4.2
    #[test]
    fn unreadable_settings_mark_nothing() {
        let listing = Listing::new(false);
        listing.spend(None);
        let root = listing.dir.path();
        let input = root.join("plan.rhei.md");
        fs::write(&input, "# Rhei: Plan\n\n## Tasks\n\n### Task 1: Spent\n**State:** work\n")
            .expect("write the plan");
        let machine_path = root.join("states.yaml");
        fs::write(&machine_path, LISTED).expect("write the machine");
        let settings_file = root.join(PROJECT_SETTINGS_RELATIVE_PATH);
        fs::create_dir_all(settings_file.parent().expect("settings parent")).expect("mkdir");
        fs::write(&settings_file, "{ not json").expect("write malformed settings");
        assert!(load_merged_settings(root).is_err(), "the settings do not load");
        let loaded = load_plan_leniently(&input).expect("load the plan");
        let resolved = resolve_state_machines_for_loaded_plan(&input, &loaded, Some(&machine_path))
            .expect("resolve the machine");
        let marks = spent_visit_marks(&input, &loaded, &resolved, loaded.rhei.tasks.iter());
        assert!(marks.is_empty(), "{marks:?}");
    }
}
