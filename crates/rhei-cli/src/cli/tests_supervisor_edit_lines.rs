// Which lines of a held step are its guarded fields, read the way the plan's
// parser reads them: trimmed and every one, compared by what they say, and
// every one of them removed when the field is put back. Also the result link
// that goes back with a hand-moved State line, and the stop a put-back the plan
// cannot load after makes.

// §AR-source-file-size.3 §FS-rhei-supervisor-rewrite.2

mod supervisor_edit_lines {
    use super::super::*;
    use super::supervisor_edits::{baseline, judge, machine, parsed_descendants, put_back, snapshot, CHAIN};

    /// `CHAIN` with `old`, which it holds once, replaced by `new`.
    fn edited(old: &str, new: &str) -> String {
        assert_eq!(CHAIN.matches(old).count(), 1, "{old:?}");
        CHAIN.replace(old, new)
    }

    /// §FS-rhei-supervisor-rewrite.2 §FS-rhei-supervisor-rewrite.8: an indented
    /// or repeated line that changes what the parser reads is a change, and its
    /// put-back removes every line the parser reads as that field.
    #[test]
    fn an_indented_or_repeated_field_line_is_put_back_whole() {
        let cases = [
            ("**Prior:** Task 1.2\n", "**Prior:** Task 1.2\n  **Assignee:** someone\n", "1.3", "**Assignee:**"),
            ("**State:** fix\n", "**State:** fix\n**State:** cancelled\n", "1.2", "**State:**"),
            ("**State:** fix\n", " **State:** cancelled\n", "1.2", "**State:**"),
            ("**Prior:** Task 1.1\n", "**Prior:** Task 1.1\n**Prior:** Task 1.3\n", "1.2", "**Prior:**"),
            ("**Prior:** Task 1.2\n", " **Prior:** Task 1.1\n", "1.3", "**Prior:**"),
            ("**Prior:** Task 1.2\n", "**Prior:** Task 1.1\n   **Prior:** Task 1.2\n", "1.3", "**Prior:**"),
        ];
        for (old, new, id, field) in cases {
            let verdict = judge(&["1.2", "1.3"], Some(&[]), &edited(old, new));
            assert_eq!(verdict.items, [format!("Task ss.{id}'s {field} line")], "{new:?}");
            assert_eq!(put_back(&verdict), CHAIN, "{new:?}");
        }
    }

    /// §FS-rhei-supervisor-rewrite.2: spacing the parser does not read is no
    /// difference, in a field line or in the heading.
    #[test]
    fn spacing_the_parser_does_not_read_is_no_difference() {
        for (old, new) in [
            ("**Prior:** Task 1.2\n", "**Prior:** Task 1.2 \n"),
            ("**Prior:** Task 1.2\n", "  **Prior:**  Task 1.2\n"),
            ("**Prior:** Task 1.1\n", "**Prior:** 1.1\n"),
            ("**State:** review\n", "**State:** `review`\n"),
            ("#### Task 1.2: Fix findings", "####  Task 1.2: Fix findings"),
        ] {
            assert_eq!(judge(&["1.2", "1.3"], Some(&[]), &edited(old, new)), RegionVerdict::default(), "{new:?}");
        }
    }

    /// §FS-rhei-supervisor-rewrite.5: on a step with history a repeated State
    /// line is text like any other, so the section is put back whole.
    #[test]
    fn a_repeated_state_line_on_a_step_with_history_is_put_back_whole() {
        let verdict = judge(&["1.3"], Some(&[]), &edited("**State:** fix\n", "**State:** fix\n**State:** fix\n"));
        assert_eq!(verdict.items, ["Task ss.1.2, which has history"]);
        assert_eq!(put_back(&verdict), CHAIN);
    }

    /// §FS-rhei-supervisor-rewrite.2: a result link beside a hand-moved terminal
    /// State line on an untouched step goes back with that line, blank line and
    /// all, so the plan the put-back leaves loads.
    #[test]
    fn a_hand_added_result_link_goes_back_with_the_state_line() {
        let now = edited("**State:** review\n", "**State:** cancelled\n")
            .replace("Read it again.\n", "Read it again.\n\n> **Result:** [ss.1.3](r.md)\n");
        let verdict = judge(&["1.2", "1.3"], Some(&[]), &now);
        assert_eq!(verdict.items, ["Task ss.1.3's **State:** line"]);
        assert_eq!(put_back(&verdict), CHAIN);
    }

    /// §FS-rhei-supervisor-rewrite.4: a child appended after a step with
    /// history, the blank line before its heading included, changes nothing of
    /// that step; when the step is put back whole for an edit of its own, the
    /// blank line stays where the visit left it.
    #[test]
    fn a_child_appended_after_a_step_with_history_changes_nothing_of_it() {
        let child = "\n#### Task 1.4: Follow-up\n**State:** fix\n**Prior:** Task 1.3\n\nMore.\n";
        let appended = format!("{CHAIN}{child}");
        assert_eq!(judge(&["1.2"], Some(&[]), &appended), RegionVerdict::default());
        let edited = appended.replace("Read it again.\n", "Read the lexer.\n");
        let verdict = judge(&["1.2"], Some(&[]), &edited);
        assert_eq!(verdict.items, ["Task ss.1.3, which has history"]);
        assert_eq!(put_back(&verdict), appended);
    }

    /// The heading of `1.3` retitled, in each shape the parser reads as the same node.
    const RETITLED_1_3: [&str; 3] = [
        "  #### Task 1.3: Re-review the lexer\n",
        "####\tTask 1.3: Re-review the lexer\n",
        "#### Task\t1.3: Re-review the lexer\n",
    ];

    /// §FS-rhei-supervisor-rewrite.4: a section starts at every line the parser
    /// reads as a node heading, so an indented heading or one with a tab in it
    /// is the same step retitled, and a child appended under such a heading is
    /// appended, with nothing of the step above it changed.
    #[test]
    fn a_heading_the_parser_reads_as_the_same_node_starts_its_section() {
        for heading in RETITLED_1_3 {
            let now = edited("#### Task 1.3: Re-review\n", heading);
            let fence = rhei_core::header::DocumentFence::body();
            let ids: Vec<&str> = plan_sections(&now, fence).iter().map(|section| section.id).collect();
            assert_eq!(ids, ["1", "1.1", "1.2", "1.3"], "{heading:?}");
            assert_eq!(judge(&["1.2", "1.3"], Some(&[]), &now), RegionVerdict::default(), "{heading:?}");
        }
        let child = "\n #### Task 1.4: Follow-up\n**State:** fix\n**Prior:** Task 1.3\n\nMore.\n";
        assert_eq!(judge(&["1.2", "1.3"], Some(&[]), &format!("{CHAIN}{child}")), RegionVerdict::default());
    }

    /// §FS-rhei-supervisor-rewrite.8: beside an indented heading, a forbidden
    /// edit is put back and the indented step is left as the visit wrote it.
    #[test]
    fn a_forbidden_edit_beside_an_indented_heading_is_put_back_alone() {
        let indented = edited("#### Task 1.3: Re-review\n", RETITLED_1_3[0]);
        let now = indented.replace("**Prior:** Task 1.1\n", "**Prior:** Task 1.3\n");
        let verdict = judge(&["1.2", "1.3"], Some(&[]), &now);
        assert_eq!(verdict.items, ["Task ss.1.2's **Prior:** line"]);
        assert_eq!(put_back(&verdict), indented);
    }

    /// §FS-rhei-supervisor-rewrite.2: Prior ids are compared as the parser keeps
    /// them, so a repeated id is a change and an order is none.
    #[test]
    fn a_repeated_prior_id_is_a_change_and_an_order_is_none() {
        let verdict = judge(&["1.2", "1.3"], Some(&[]), &edited("**Prior:** Task 1.2\n", "**Prior:** 1.2, Task 1.2\n"));
        assert_eq!(verdict.items, ["Task ss.1.3's **Prior:** line"]);
        assert_eq!(put_back(&verdict), CHAIN);
        fn prior<'a>(lines: &[&'a str]) -> Vec<&'a str> {
            SectionFields::read(lines).prior
        }
        let both = prior(&["#### Task 1.3: R\n", "**Prior:** Task 1.1, Task 1.2\n"]);
        assert_eq!(both, prior(&["#### Task 1.3: R\n", "**Prior:** 1.2\n", "**Prior:** Task 1.1\n"]));
        assert_ne!(both, prior(&["#### Task 1.3: R\n", "**Prior:** Task 1.1, Task 1.2, 1.2\n"]));
    }

    /// §FS-rhei-supervisor-rewrite.8.1: where the split disagrees with the plan
    /// as loaded, at spawn or at the reload, nothing is compared or put back,
    /// even an edit that would be, and the run says why, uncharged.
    #[test]
    fn sections_the_loaded_plan_does_not_confirm_put_nothing_back() {
        let rewired = edited("**Prior:** Task 1.1\n", "**Prior:** Task 1.3\n");
        let mut spawn_disagrees = baseline(&["1.2", "1.3"]);
        spawn_disagrees.descendants.insert("ss.1.9".into());
        let exit = parsed_descendants(&rewired);
        let unconfirmed = RegionVerdict { unconfirmed: true, ..RegionVerdict::default() };
        let judged = judge_region(&spawn_disagrees, Some(&BTreeMap::new()), &snapshot(CHAIN), "1", &rewired, &exit);
        assert_eq!(judged.expect("region").verdict, unconfirmed, "the spawn split disagrees");
        let mut reloaded = exit.clone();
        reloaded.remove("ss.1.3");
        let at_spawn = baseline(&["1.2", "1.3"]);
        let judged = judge_region(&at_spawn, Some(&BTreeMap::new()), &snapshot(CHAIN), "1", &rewired, &reloaded);
        assert_eq!(judged.expect("region").verdict, unconfirmed, "the exit split disagrees");
        assert_eq!(
            sections_unconfirmed_warning("ss.1"),
            "warning: Task ss.1's visit: the run could not read its subtree's sections as the \
             parser does,\n         so it checked nothing on this attempt; the attempt is not charged."
        );
    }

    /// A supervisor over a finished step and an untouched one whose spawn Prior
    /// names a step that is gone, so putting that Prior back breaks the plan.
    const STEER: &str = "### Task 1: Steer\n**State:** pending\n\nSteer it.\n\n\
        #### Task 1.1: First\n**State:** completed\n\nDone.\n\n\
        #### Task 1.2: Second\n**State:** pending\n**Prior:** Task 1.9\n\nNext.\n";

    /// §FS-rhei-supervisor-rewrite.8 §FS-rhei-run.3.7.6: a put-back after which
    /// the plan does not load stops the run, and the stop names the supervising
    /// task, what was put back, where, and what the visit wrote, beside the
    /// loader's own words. No run reaches it end to end: here the spawn text is
    /// one no run could have loaded.
    #[test]
    fn a_put_back_the_plan_cannot_load_after_stops_the_run_attributed() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let ws = dir.path().join("ws");
        fs::create_dir_all(ws.join("runtime/logs")).expect("logs dir");
        fs::create_dir_all(ws.join("tasks")).expect("tasks dir");
        fs::write(ws.join("index.rhei.md"), "# Rhei: Put-back stop\n").expect("index");
        let file = ws.join("tasks/01-t.md");
        fs::write(&file, STEER.replace("Task 1.9", "Task 1.1")).expect("the task file loads");
        let supervision = SupervisorBaseline {
            prefix: "ws.".into(),
            untouched: ["ws.1.2".to_string()].into(),
            descendants: ["ws.1.1".to_string(), "ws.1.2".to_string()].into(),
            ledgers: Vec::new(),
            machine: machine(),
        };
        let snapshot = snapshot_region(STEER, rhei_core::header::DocumentRole::TaskFile, "1");
        let region = InFlightRegion {
            file: file.clone(),
            snapshot: snapshot.expect("region"),
            live: 1,
            supervision: Some(supervision),
        };
        let mut regions = WorkerRegions {
            armed: true,
            root: Some(ws.clone()),
            in_flight: [("ws.1".to_string(), region)].into(),
            held: BTreeMap::new(),
            stopped: false,
            refusals: BTreeMap::new(),
            put_back_stop: None,
            last_loaded: None,
        };
        let attempt = spawn_plan_for_test(&ws.join("runtime/logs/task-ws.1-steer.log"));
        let lease = WorkerRegionLease {
            task_id: Some("ws.1".into()),
            state: "steer".into(),
            input: ws.clone(),
            budget: AttemptBudget::Visit(2),
            recovery: HaltRecovery::Visit { configured: 2, checkpoints: None },
        };
        let mut release = PendingSlotRelease::hold(
            Arc::new(rhei_tui::NullSink),
            SlotRelease {
                slot: 0,
                task: "ws.1".into(),
                from: "steer".into(),
                to: "steer".into(),
                log_path: attempt.log.clone(),
                outcome: rhei_tui::TaskOutcome::Completed,
                finished_at: std::time::Instant::now(),
                wall_clock: std::time::SystemTime::now(),
                exit_code: Some(0),
                duration_ms: 1,
                configuration_fallbacks: Vec::new(),
            },
        );

        let revert = lease.exited_in(&mut regions, &attempt, &mut release).expect("a put-back");
        let items = revert.put_back.map(|notice| notice.items);
        assert_eq!(items, Some(vec!["Task ws.1.2's **Prior:** line".to_string()]));
        assert!(fs::read_to_string(&file).expect("task file").contains("**Prior:** Task 1.9"));
        assert!(regions.stopped, "the run stops on the put-back");

        // Every reload after it reports the stop, a plan that still parses included.
        let stop = regions.stopped_report(locate_plan_break(&ws), miette!("a bare loader error"));
        let said = stop.to_string();
        // Joined, not written with `/`: the stop spells a path the way the platform does.
        // §REQ-cross-platform.5
        let file = Path::new("tasks").join("01-t.md");
        let text = Path::new("runtime").join("logs").join("task-ws.1-steer.reverted.md");
        assert_eq!(
            said,
            format!(
                "Task ws.1's put-back broke the plan at {}:11: the run put back \
                 Task ws.1.2's **Prior:** line from its visit, and what the visit wrote is \
                 {}.\n\n\
                 The plan no longer validates:\n  - Task ws.1.2 depends on missing Task ws.1.9",
                file.display(),
                text.display()
            )
        );
        let help = stop.help().map(|help| help.to_string()).unwrap_or_default();
        assert!(help.contains("using what the visit wrote"), "{help}");
        assert_eq!(regions.put_back_report().map(|report| report.to_string()), Some(said));
    }
}
