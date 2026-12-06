// What a supervising attempt may not change in its subtree, judged as text:
// the sections a region splits into, each guarded line, the recorded moves a
// ledger gained, where a deleted step returns, and what the operator and the
// retry are told — below the run, so a wrong verdict shows up here rather than
// as a wrong put-back three layers away. Also the one reader `rhei remove`
// shares, and the three prompt surfaces.

// §AR-source-file-size.3 §FS-rhei-supervisor-rewrite

mod supervisor_edits {
    use super::super::*;
    use super::{memory_context, memory_dir};

    /// A supervisor with one finished step and two it holds, the second waiting on the first.
    pub(super) const CHAIN: &str = "\
### Task 1: Harden the parser
**State:** supervising

Own body.

#### Task 1.1: Review parser
**State:** completed

Read the parser.

> **Result:** [ss.1.1](runtime/results/ss.1.1.md)

#### Task 1.2: Fix findings
**State:** fix
**Prior:** Task 1.1

Fix what the review found.

#### Task 1.3: Re-review
**State:** review
**Prior:** Task 1.2

Read it again.
";

    pub(super) fn machine() -> rhei_validator::StateMachine {
        rhei_validator::StateMachine::from_yaml_str(
            r#"
name: rewrite-test
version: 1
states:
  supervising:
    initial: true
    description: Steer the subtree
    execute_on: child-terminal
    agent: mock
    instructions: Steer it.
  review:
    description: Review
    instructions: Review it.
  fix:
    description: Fix
    instructions: Fix it.
  completed:
    description: Done
    final: true
  cancelled:
    description: Dropped
    final: true
transitions:
  - { from: supervising, to: supervising }
  - { from: supervising, to: completed }
  - { from: review, to: fix }
  - { from: review, to: completed }
  - { from: fix, to: completed }
  - { from: "*", to: cancelled }
"#,
        )
        .expect("machine parses")
    }

    pub(super) fn baseline(untouched: &[&str]) -> SupervisorBaseline {
        SupervisorBaseline {
            prefix: "ss.".to_string(),
            untouched: untouched.iter().map(|id| format!("ss.{id}")).collect(),
            descendants: parsed_descendants(CHAIN),
            ledgers: Vec::new(),
            machine: machine(),
        }
    }

    /// What the plan parser makes of `1`'s descendants in `text`, a task file's
    /// body, `ss.`-qualified: the set a loaded plan holds. §FS-rhei-supervisor-rewrite.8.1
    pub(super) fn parsed_descendants(text: &str) -> BTreeSet<String> {
        let kinds = "---\nstructure:\n  nodeKinds: [task, bug]\n---\n";
        let rhei = rhei_core::parse(&format!("# Rhei: t\n{kinds}\n## Tasks\n\n{text}")).expect("parses");
        let top = rhei.tasks.iter().find(|task| task.id.to_string() == "1").expect("Task 1");
        descendant_ids(top).into_iter().map(|id| format!("ss.{id}")).collect()
    }

    pub(super) fn snapshot(text: &str) -> RegionSnapshot {
        RegionSnapshot {
            heading: "### Task 1: Harden the parser".to_string(),
            text: text.to_string(),
            following: None,
            role: rhei_core::header::DocumentRole::TaskFile,
        }
    }

    /// The verdict on `now` against `CHAIN`, with `1.2` and `1.3` untouched
    /// unless `untouched` says otherwise.
    pub(super) fn judge(untouched: &[&str], moves: Option<&[(&str, &str)]>, now: &str) -> RegionVerdict {
        let baseline = baseline(untouched);
        let moves: Option<BTreeMap<String, RecordedMoves>> = moves.map(|rows| {
            let rows: Vec<String> = rows.iter().map(|(id, to)| format!("ss.{id} fix@{to}\n")).collect();
            let ledger = rows.concat();
            let mut moves = BTreeMap::new();
            moves_after("", &ledger, &baseline.machine, &mut moves).expect("rows parse");
            moves
        });
        let judged = judge_region(&baseline, moves.as_ref(), &snapshot(CHAIN), "1", now, &parsed_descendants(now))
            .expect("the region is found");
        assert_eq!((judged.start, judged.end), (0, now.len()), "the region is the whole file");
        judged.verdict
    }

    pub(super) fn put_back(verdict: &RegionVerdict) -> &str {
        verdict.put_back.as_deref().expect("something is put back")
    }

    /// §FS-rhei-supervisor-rewrite.4: a node heading at any depth starts a section,
    /// a heading quoted in a fence does not, and the region ends at the next
    /// heading no deeper than the supervisor's.
    #[test]
    fn sections_split_at_any_depth_and_skip_fenced_headings() {
        let text = "### Task 1: Top\n**State:** supervising\n\nOwn.\n\n\
                    #### Task 1.1: Child\n**State:** review\n\n```\n#### Task 1.9: Quoted\n```\n\n\
                    ##### Task 1.1.1: Grandchild\n**State:** fix\n\n\
                    #### Task 1.2: Second\n**State:** fix\n\n\
                    ### Task 2: Other\n**State:** fix\n";
        let fence = rhei_core::header::DocumentFence::body();
        let ids: Vec<&str> = plan_sections(text, fence).iter().map(|s| s.id).collect();
        assert_eq!(ids, ["1", "1.1", "1.1.1", "1.2", "2"]);
        let region = region_sections(text, rhei_core::header::DocumentFence::body(), "1")
            .expect("region");
        let ids: Vec<&str> = region.descendants.iter().map(|s| s.id).collect();
        assert_eq!(ids, ["1.1", "1.1.1", "1.2"]);
        assert_eq!(region.own.text, "### Task 1: Top\n**State:** supervising\n\nOwn.\n\n");
        assert!(region.descendants[0].text.contains("#### Task 1.9: Quoted"));
        assert_eq!(&text[region.end..], "### Task 2: Other\n**State:** fix\n");
    }

    /// §FS-rhei-supervisor-rewrite.1: the title and body of an untouched step are
    /// the supervisor's, a `**Target:**` line included.
    #[test]
    fn a_rewrite_of_an_untouched_step_stands() {
        let now = CHAIN.replace(
            "#### Task 1.2: Fix findings\n**State:** fix\n**Prior:** Task 1.1\n\nFix what the review found.\n",
            "#### Task 1.2: Fix the lexer\n**State:** fix\n**Prior:** Task 1.1\n**Target:** lexer\n\nReject it.\n",
        );
        assert_eq!(judge(&["1.2", "1.3"], Some(&[]), &now), RegionVerdict::default());
    }

    /// §FS-rhei-supervisor-rewrite.2 §FS-rhei-supervisor-rewrite.8: each guarded
    /// line is put back alone and the rewrite around it stays; a removed line
    /// returns after the line it followed at spawn.
    #[test]
    fn each_guarded_line_of_an_untouched_step_is_put_back_alone() {
        let now = CHAIN.replace(
            "#### Task 1.2: Fix findings\n**State:** fix\n**Prior:** Task 1.1\n\nFix what the review found.\n",
            "#### Bug 1.2: Fix the lexer\n**State:** cancelled\n**Assignee:** someone\n\nReject it.\n",
        );
        let verdict = judge(&["1.2", "1.3"], Some(&[]), &now);
        assert_eq!(
            verdict.items,
            ["Task ss.1.2's heading, **State:**, **Prior:** and **Assignee:** lines"]
        );
        let fixed = Chain::section(put_back(&verdict), "1.2");
        assert_eq!(
            fixed,
            "#### Task 1.2: Fix the lexer\n**State:** fix\n**Prior:** Task 1.1\n\nReject it.\n\n"
        );
        assert_eq!(&put_back(&verdict)[verdict.first..][..13], "#### Task 1.2");
    }

    /// §FS-rhei-supervisor-rewrite.6: a State line is compared by name, so a
    /// visit suffix is no difference; a changed Prior is put back.
    #[test]
    fn a_state_is_compared_by_name_and_a_changed_prior_is_put_back() {
        let suffixed = CHAIN.replace("**State:** fix\n", "**State:** fix-2\n");
        assert_eq!(judge(&["1.2", "1.3"], Some(&[]), &suffixed), RegionVerdict::default());
        let changed = CHAIN.replace("**State:** review\n**Prior:** Task 1.2\n", "**State:** review\n**Prior:** Task 1.1, Task 1.2\n");
        let verdict = judge(&["1.2", "1.3"], Some(&[]), &changed);
        assert_eq!(verdict.items, ["Task ss.1.3's **Prior:** line"]);
        assert_eq!(put_back(&verdict), CHAIN);
    }

    /// §FS-rhei-supervisor-rewrite.6: the rows after the ledger's text at spawn
    /// are the attempt's moves; a ledger that no longer starts with that text
    /// gives none. §FS-rhei-supervisor-rewrite.6.1
    #[test]
    fn recorded_moves_are_the_rows_after_the_spawn_text() {
        let machine = machine();
        let spawn = "ss.1.1 review@completed\n";
        let mut moves = BTreeMap::new();
        let now = format!("{spawn}ss.2 fix@completed\nss.1.3 review@fix\nss.1.3 fix@cancelled\n");
        moves_after(spawn, &now, &machine, &mut moves).expect("the ledger kept its text");
        assert_eq!(moves["ss.1.3"], RecordedMoves { last: "cancelled".into(), terminal: true });
        assert!(!moves.contains_key("ss.1.1"), "a row from before the spawn is not the attempt's");
        let mut rewritten = BTreeMap::new();
        assert!(moves_after(spawn, "ss.2 fix@completed\n", &machine, &mut rewritten).is_none());
    }

    /// §FS-rhei-supervisor-rewrite.6: a hand edit on top of a recorded move is put
    /// back to the recorded state.
    #[test]
    fn a_hand_edit_on_top_of_a_recorded_move_is_put_back_to_it() {
        let now = CHAIN.replace("**State:** review\n", "**State:** completed\n");
        let verdict = judge(&["1.2", "1.3"], Some(&[("1.3", "cancelled")]), &now);
        assert_eq!(verdict.items, ["Task ss.1.3's **State:** line"]);
        assert!(Chain::section(put_back(&verdict), "1.3").contains("\n**State:** cancelled\n"));
    }

    /// §FS-rhei-supervisor-rewrite.6: a recorded terminal move adds a result link
    /// and drops the claim, on an untouched step and on one with history alike;
    /// with no such move a dropped claim is put back.
    #[test]
    fn a_recorded_terminal_move_may_drop_the_claim() {
        let claimed = CHAIN.replace("**Prior:** Task 1.1\n", "**Prior:** Task 1.1\n**Assignee:** someone\n");
        let baseline = baseline(&["1.3"]);
        let cancelled = claimed
            .replace("**State:** fix\n", "**State:** cancelled\n")
            .replace("**Assignee:** someone\n", "")
            .replace("Fix what the review found.\n", "Fix what the review found.\n\n> **Result:** [ss.1.2](runtime/results/ss.1.2.md)\n");
        for untouched in [true, false] {
            let mut judged = baseline.clone();
            if untouched {
                judged.untouched.insert("ss.1.2".into());
            }
            let mut moves = BTreeMap::new();
            moves_after("", "ss.1.2 fix@cancelled\n", &judged.machine, &mut moves).expect("row");
            let reloaded = parsed_descendants(&cancelled);
            let verdict = judge_region(&judged, Some(&moves), &snapshot(&claimed), "1", &cancelled, &reloaded)
                .expect("region")
                .verdict;
            assert_eq!(verdict, RegionVerdict::default(), "untouched: {untouched}");
        }
        let dropped = claimed.replace("**Assignee:** someone\n", "");
        let mut judged = baseline.clone();
        judged.untouched.insert("ss.1.2".into());
        let reloaded = parsed_descendants(&dropped);
        let verdict = judge_region(&judged, Some(&BTreeMap::new()), &snapshot(&claimed), "1", &dropped, &reloaded)
            .expect("region")
            .verdict;
        assert_eq!(verdict.items, ["Task ss.1.2's **Assignee:** line"]);
        assert_eq!(verdict.put_back.as_deref(), Some(claimed.as_str()));
    }

    /// §FS-rhei-supervisor-rewrite.5 §FS-rhei-supervisor-rewrite.6: a step with
    /// history is put back whole, keeping the move recorded beside the edit.
    #[test]
    fn a_step_with_history_is_put_back_whole_keeping_its_recorded_move() {
        let edited = CHAIN.replace("Read the parser.\n", "Read the lexer instead.\n");
        let verdict = judge(&["1.2", "1.3"], Some(&[]), &edited);
        assert_eq!(verdict.items, ["Task ss.1.1, which has history"]);
        assert_eq!(put_back(&verdict), CHAIN);

        let cancelled = CHAIN
            .replace("**State:** fix\n", "**State:** cancelled\n")
            .replace("Fix what the review found.\n", "Fix the lexer.\n\n> **Result:** [ss.1.2](r.md)\n");
        let verdict = judge(&["1.3"], Some(&[("1.2", "cancelled")]), &cancelled);
        assert_eq!(verdict.items, ["Task ss.1.2, which has history"]);
        assert_eq!(
            Chain::section(put_back(&verdict), "1.2"),
            "#### Task 1.2: Fix findings\n**State:** cancelled\n**Prior:** Task 1.1\n\n\
             Fix what the review found.\n\n> **Result:** [ss.1.2](r.md)\n\n"
        );
    }

    /// §FS-rhei-supervisor-rewrite.6.1: after a ledger was rewritten no State,
    /// result or claim line is put back, the change is reported, and the rest is
    /// still compared.
    #[test]
    fn a_rewritten_ledger_puts_back_no_runtime_line_and_says_so() {
        let reset = CHAIN
            .replace("**State:** completed\n", "**State:** review\n")
            .replace("\n> **Result:** [ss.1.1](runtime/results/ss.1.1.md)\n", "");
        let verdict = judge(&["1.2", "1.3"], None, &reset);
        assert_eq!(verdict, RegionVerdict { ledger_rewritten: true, ..RegionVerdict::default() });

        let rewired = reset.replace("**Prior:** Task 1.2\n", "**Prior:** Task 1.1\n");
        let verdict = judge(&["1.2", "1.3"], None, &rewired);
        assert_eq!(verdict.items, ["Task ss.1.3's **Prior:** line"]);
        assert!(verdict.ledger_rewritten);
        assert_eq!(put_back(&verdict), reset, "the reset stays, the Prior goes back");
        assert_eq!(judge(&["1.2", "1.3"], None, CHAIN), RegionVerdict::default());
    }

    /// §FS-rhei-supervisor-rewrite.8: a deleted section returns in front of the
    /// first heading that followed it at spawn and is still here, or at the
    /// region's end; a run of them in its order at spawn.
    #[test]
    fn deleted_sections_return_where_they_stood() {
        let without = |ids: &[&str]| {
            ids.iter().fold(CHAIN.to_string(), |text, id| {
                text.replace(&Chain::section(CHAIN, id), "")
            })
        };
        for gone in [&["1.2"][..], &["1.1", "1.2"], &["1.2", "1.3"], &["1.3"]] {
            let verdict = judge(&["1.2", "1.3"], Some(&[]), &without(gone));
            assert_eq!(put_back(&verdict), CHAIN, "deleted {gone:?}");
            let items: Vec<String> =
                gone.iter().map(|id| format!("Task ss.{id}, which was deleted or renumbered")).collect();
            assert_eq!(verdict.items, items);
        }
        let renumbered = CHAIN.replace("#### Task 1.3: Re-review", "#### Task 1.4: Re-review");
        let verdict = judge(&["1.2", "1.3"], Some(&[]), &renumbered);
        assert_eq!(verdict.items, ["Task ss.1.3, which was deleted or renumbered"]);
        let original = Chain::section(CHAIN, "1.3");
        assert_eq!(put_back(&verdict), format!("{renumbered}{original}"), "the new id stays too");
    }

    /// §FS-rhei-supervisor-rewrite.4: text added at the end of the file is the
    /// last descendant's, kept on an untouched step and put back on one with history.
    #[test]
    fn text_appended_at_the_end_is_the_last_steps() {
        let appended = format!("{CHAIN}\nAll steps are closed.\n");
        assert_eq!(judge(&["1.2", "1.3"], Some(&[]), &appended), RegionVerdict::default());
        let verdict = judge(&["1.2"], Some(&[]), &appended);
        assert_eq!(verdict.items, ["Task ss.1.3, which has history"]);
        assert_eq!(put_back(&verdict), CHAIN);
    }

    fn revert(notice: PutBackNotice, charged: bool) -> WorkerRevert {
        WorkerRevert {
            task_id: "ss.1".into(),
            state: "supervising".into(),
            location: "tasks/01-harden-the-parser.md:11".into(),
            message: String::new(),
            reverted_display: "runtime/logs/task-ss.1-supervising-2.reverted.md".into(),
            charged: 1,
            attempt_charged: charged,
            budget: AttemptBudget::Visit(2),
            recovery: HaltRecovery::Visit { configured: 2, checkpoints: None },
            of: InvocationVisit { visit: 1, identity: None },
            put_back: Some(notice),
        }
    }

    /// §FS-rhei-supervisor-rewrite.10: the warning, its ledger line, the
    /// uncharged variant, and the retry's sentence, word for word.
    #[test]
    fn the_operator_and_the_retry_are_told_what_was_put_back() {
        let items = vec![
            "Task ss.1.1, which has history".to_string(),
            "Task ss.1.3's **Prior:** line".to_string(),
        ];
        let notice = PutBackNotice { items: items.clone(), ledger_rewritten: false };
        assert_eq!(
            revert(notice.clone(), true).warning(),
            "warning: Task ss.1's visit changed what a supervisor may not change at tasks/01-harden-the-parser.md:11:\n\
             \x20        Task ss.1.1, which has history; Task ss.1.3's **Prior:** line.\n\
             \x20        Put those back as they were before this attempt and kept its other edits; attempt 1 of 2 spent.\n\
             \x20        What it wrote is runtime/logs/task-ss.1-supervising-2.reverted.md\n\
             \x20 help: rewrite only the title and body of a step marked (untouched); keep every heading id, **State:**, **Prior:** and **Assignee:** line as it is"
        );
        let rewritten = revert(PutBackNotice { ledger_rewritten: true, ..notice }, false).warning();
        assert!(rewritten.contains("edits; the attempt is not charged.\n"), "{rewritten}");
        assert!(rewritten.contains(
            ".reverted.md\n         The transition ledger no longer starts with what it held when this \
             attempt spawned, so no **State:**, result or **Assignee:** line was put back.\n  help: "
        ), "{rewritten}");
        assert_eq!(
            ledger_rewritten_warning("ss.1"),
            "warning: Task ss.1's visit: the transition ledger no longer starts with what it held when this attempt spawned,\n\
             \x20        so no **State:**, result or **Assignee:** line was put back; the attempt is not charged."
        );
        let record = PutBackRecord {
            location: "tasks/01-harden-the-parser.md:11".into(),
            items,
            text: PathBuf::from("runtime/logs/task-ss.1-supervising-2.reverted.md"),
        };
        assert_eq!(
            put_back_retry_sentence(&record, "runtime/logs/task-ss.1-supervising-2.reverted.md"),
            " Its edit changed what a supervisor may not change \u{2014} Task ss.1.1, which has history; \
             Task ss.1.3's `**Prior:**` line \u{2014} so the run put those back and kept its other edits; \
             what it wrote is in `runtime/logs/task-ss.1-supervising-2.reverted.md`."
        );
    }

    /// §FS-rhei-supervisor-rewrite.9 §FS-rhei-run-json.2.1: a put-back that spends the
    /// visit halts naming the put-back, and its record owes no file, as a restore's does.
    #[test]
    fn a_put_back_that_spends_the_visit_records_that_it_owes_no_file() {
        let notice = PutBackNotice { items: vec!["Task ss.1.3's **Prior:** line".into()], ledger_rewritten: false };
        let halt = revert(notice, true).spent_visit(2);
        assert!(halt.line().contains(PUT_BACK_OWED), "{}", halt.line());
        let record = halt.record().expect("a visit's put-back names `rhei retry`");
        assert_eq!(
            (record.reason_code.as_str(), record.hold.as_str(), record.owed.len()),
            ("attempts_spent", "unmet", 0)
        );
        assert_eq!((record.task.as_str(), record.spent, record.allowance), ("ss.1", 1, 2));
    }

    /// §FS-rhei-supervisor-rewrite.10 §FS-rhei-agents.8.4: a record written before
    /// the field existed reads as before, and one with it routes as undone.
    #[test]
    fn a_spawn_record_without_a_put_back_reads_as_before() {
        let old = r#"{"task":"ss.1","state":"supervising","moves":1,"attempt":1,"charged":1,
            "kind":"agent","worker":"mock","log":"runtime/logs/task-ss.1-supervising.log",
            "started":"s","ended":"e","duration":"1s","code":0,"ending":"exited"}"#;
        let mut record: SpawnRecord = serde_json::from_str(old).expect("an old record reads");
        assert!(record.put_back.is_none() && !record.edit_undone());
        record.put_back = Some(PutBackRecord {
            location: "tasks/a.md:3".into(),
            items: vec!["Task ss.1.2's **State:** line".into()],
            text: PathBuf::from("runtime/logs/x.reverted.md"),
        });
        let json = serde_json::to_string(&record).expect("serializes");
        let read: SpawnRecord = serde_json::from_str(&json).expect("reads back");
        assert_eq!(read.put_back, record.put_back);
        assert!(read.edit_undone());
    }

    const PANTA: &str = "# Panta: Rewrite Test\n";

    /// A supervisor over a finished step and two held ones, the second waiting on the first.
    const FLOW: &str = "# Rhei: Rewrite Test\n\n## Tasks\n\n\
        ### Task 1: Harden\n**State:** supervising\n\nSteer it.\n\n\
        #### Task 1.1: Review\n**State:** completed\n\nDone.\n\n\
        #### Task 1.2: Fix\n**State:** fix\n\nFix it.\n\n\
        #### Task 1.3: Re-review\n**State:** review\n**Prior:** Task 1.2\n\nRead again.\n";

    /// §FS-rhei-supervisor-rewrite.3 §FS-rhei-remove.2: the reader `rhei remove`
    /// uses, asked for its evidence half: a step others wait on is untouched, a
    /// terminal one is not, and evidence that cannot be read counts as acting.
    #[test]
    fn untouched_is_the_evidence_half_of_removal() {
        let dir = memory_dir(&[("index.panta.md", PANTA), ("flow.rhei.md", FLOW)]);
        let project = dir.path().to_path_buf();
        let loaded = load_plan(&project).expect("project loads");
        let machine = machine();
        assert!(ticket_untouched(&loaded, &project, "flow.1.2", &machine), "a dependent is no evidence");
        let refusal = assess_removal(&loaded, &project, "flow.1.2", &machine).expect("assessed");
        assert!(refusal.refused(), "removal still refuses it for its dependent");
        assert!(!ticket_untouched(&loaded, &project, "flow.1.1", &machine), "terminal is touched");
        fs::create_dir_all(project.join("runtime/events.jsonl")).expect("an unreadable event log");
        assert!(!ticket_untouched(&loaded, &project, "flow.1.3", &machine), "unreadable is touched");
    }

    /// §FS-rhei-supervisor-rewrite.13 §FS-rhei-supervisor-rewrite.14: a
    /// supervising prompt the run checks grants the rewrite, carries the
    /// supervising trail bullet and marks the untouched children; without the
    /// run's verdicts it reads as before.
    #[test]
    fn a_checked_supervisors_prompt_grants_the_rewrite_and_marks_children() {
        let dir = memory_dir(&[("index.panta.md", PANTA), ("flow.rhei.md", FLOW)]);
        let project = dir.path().to_path_buf();
        let loaded = load_plan(&project).expect("project loads");
        let machine = machine();
        let task = find_task_by_id_str(&loaded.rhei.tasks, "flow.1").expect("supervisor");
        let mut memory = prompt_memory(&loaded, &project, &project.join("runtime"), BTreeSet::new());
        let manual = {
            let context = memory_context(&project, &project, &loaded, &memory, &machine, task, "supervising");
            compose_agent_prompt(&context).expect("composes")
        };
        memory.supervision = Some(SupervisorBaseline {
            prefix: "flow.".into(),
            untouched: ["flow.1.2".to_string(), "flow.1.3".to_string()].into(),
            descendants: descendant_ids(task),
            ledgers: Vec::new(),
            machine: machine.clone(),
        });
        let context = memory_context(&project, &project, &loaded, &memory, &machine, task, "supervising");
        let checked = compose_agent_prompt(&context).expect("composes");
        let marks = "- Task flow.1.1: Review [completed]\n\
                     - Task flow.1.2: Fix [fix] (untouched)\n\
                     - Task flow.1.3: Re-review [review] (untouched)\n";
        assert!(checked.contains(marks), "{checked}");
        assert!(checked.contains(SUPERVISOR_REWRITE_PERMISSION.trim_end()), "{checked}");
        assert!(checked.contains("Your own body ends at your first child's heading"), "{checked}");
        assert!(!manual.contains("(untouched)") && !manual.contains("You may also rewrite"), "{manual}");
        assert!(
            manual.contains("and append child tasks under your own task. Do not edit `**State:**` lines or any other task's body.\n"),
            "{manual}"
        );
    }

    /// The section of `id` in `text`, the way the region reader splits it.
    pub(super) struct Chain;

    impl Chain {
        pub(super) fn section(text: &str, id: &str) -> String {
            plan_sections(text, rhei_core::header::DocumentFence::body())
                .into_iter()
                .find(|section| section.id == id)
                .map(|section| section.text.to_string())
                .unwrap_or_else(|| panic!("no section {id} in:\n{text}"))
        }
    }
}
