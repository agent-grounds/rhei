// The pool's side of a slot filled while other workers run, below the run: the
// change probe's four inputs, a slice reload that fails, and which stall a new
// ledger line lets back in. The e2e cases show the starts; these pin the parts
// a run cannot force into one order.

// §AR-source-file-size.3 §FS-rhei-inflight-refill

mod inflight_refill {
    use super::super::*;

    const PLAN: &str = "# Rhei: Plan\n\n## Tasks\n\n### Task 1: Long\n**State:** slow\n\n### Task 2: Other\n**State:** win\n";

    /// Coarse file clocks tick in milliseconds; a pause keeps two writes apart.
    fn tick() {
        std::thread::sleep(Duration::from_millis(20));
    }

    fn append(path: &Path, text: &str) {
        use std::io::Write as _;
        let mut file = fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
        file.write_all(text.as_bytes()).unwrap();
    }

    /// A plan root with a ledger and a log directory, and a probe watching it.
    fn watched() -> (tempfile::TempDir, PathBuf, InflightRefill) {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().to_path_buf();
        fs::create_dir_all(root.join("runtime/logs")).unwrap();
        fs::write(root.join("runtime/state-transitions.log"), "workspace.1 slow@slow\n").unwrap();
        let plan = root.join("plan.rhei.md");
        fs::write(&plan, PLAN).unwrap();
        let mut probe = InflightRefill::new(&plan, &root, &root.join("runtime"));
        probe.task_roots.insert("workspace.2".into(), root.clone());
        (dir, plan, probe)
    }

    /// The probe sees nothing on an untouched project, and a move on each of
    /// its four inputs, once per change. §FS-rhei-inflight-refill.2
    #[test]
    fn the_probe_moves_on_each_input_and_only_on_a_change() {
        let (dir, plan, mut probe) = watched();
        let root = dir.path();
        let mut holds = EmptyVisitHolds::default();
        assert!(probe.moved(&holds, 10), "the first probe has nothing to compare with");
        assert!(!probe.moved(&holds, 10), "an untouched project is no move");

        tick();
        append(&root.join("runtime/state-transitions.log"), "workspace.2 blocked@win\n");
        assert!(probe.moved(&holds, 10), "1: the ledger grew");
        assert!(!probe.moved(&holds, 10));

        tick();
        append(&plan, "\nA note.\n");
        assert!(probe.moved(&holds, 10), "2: a plan file changed");
        assert!(!probe.moved(&holds, 10));

        tick();
        fs::write(root.join("new-member.md"), "").unwrap();
        assert!(probe.moved(&holds, 10), "2: the project root gained an entry");
        assert!(!probe.moved(&holds, 10));

        probe.deadline = Some(20);
        assert!(!probe.moved(&holds, 19), "3: a deadline still ahead is no move");
        assert!(probe.moved(&holds, 20), "3: the deadline passed");
        assert!(!probe.moved(&holds, 21), "3: a passed deadline moves once");

        let stray = root.join("runtime/logs/task-workspace.2-win.log");
        fs::write(&stray, "").unwrap();
        holds.keep_halted("workspace.2");
        assert!(probe.moved(&holds, 21), "4: a halted stall is watched from now on");
        assert!(!probe.moved(&holds, 21));
        tick();
        fs::rename(&stray, root.join("moved-away.log")).unwrap();
        assert!(probe.moved(&holds, 21), "4: the refused log name was freed");
        assert!(!probe.moved(&holds, 21));
    }

    /// A slice reload that meets a broken plan fails at once rather than
    /// waiting for the culprit, and the slice keeps the stamp it failed on: the
    /// next reload is due only once something moves again.
    /// §FS-rhei-inflight-refill.4
    #[test]
    fn a_failed_slice_reload_waits_for_nobody_and_retries_only_on_a_further_move() {
        let (_dir, plan, mut probe) = watched();
        let holds = EmptyVisitHolds::default();
        assert!(probe.moved(&holds, 10));
        tick();
        fs::write(&plan, PLAN.replace("### Task 2: Other", "### Task 1: Other")).unwrap();
        assert!(probe.moved(&holds, 10), "the half-written edit is a move");

        let started = Instant::now();
        assert!(load_slice_plan(&plan).is_err(), "the broken plan does not load");
        assert!(started.elapsed() < INFLIGHT_SLICE, "a slice reload waits for nobody");
        assert!(!probe.moved(&holds, 10), "the failed stamp stands until a further move");
        assert!(!probe.moved(&holds, 11));

        tick();
        fs::write(&plan, PLAN).unwrap();
        assert!(probe.moved(&holds, 11), "the repaired plan is a further move");
        assert!(load_slice_plan(&plan).is_ok(), "the repaired plan loads");
    }

    /// A ledger line on child 2.1, written after its supervisor was held for an
    /// empty visit, releases that supervisor and no other stall: not a held
    /// supervisor elsewhere, not an ordinary stalled ticket.
    /// §FS-rhei-inflight-refill.5.1
    #[test]
    fn a_ledger_line_on_a_child_releases_only_the_supervisor_above_it() {
        let (dir, _plan, _probe) = watched();
        let root = dir.path().to_path_buf();
        let roots: HashMap<String, PathBuf> = [
            ("workspace.2".to_string(), root.clone()),
            ("workspace.3".to_string(), root.clone()),
        ]
        .into_iter()
        .collect();
        let mut holds = EmptyVisitHolds::default();
        holds.hold("workspace.2", &root, &roots);
        holds.hold("workspace.3", &root, &roots);
        let mut stalled: HashSet<String> =
            ["workspace.2", "workspace.3", "workspace.5"].map(String::from).into_iter().collect();

        assert!(!holds.release_moved_below(&mut stalled), "nothing written since the holds");
        append(&root.join("runtime/state-transitions.log"), "workspace.5 other@other\n");
        assert!(!holds.release_moved_below(&mut stalled), "a line on a non-descendant releases nothing");

        append(&root.join("runtime/state-transitions.log"), "workspace.2.1 parked@cancelled\n");
        assert!(holds.release_moved_below(&mut stalled));
        let left: BTreeSet<&str> = stalled.iter().map(String::as_str).collect();
        assert_eq!(left, BTreeSet::from(["workspace.3", "workspace.5"]));
        assert!(!holds.is_held("workspace.2") && holds.is_held("workspace.3"));

        // The ledger may spell the child by its local id.
        assert!(ticket_is_below("workspace.3", "3.1"));
        assert!(!ticket_is_below("workspace.3", "31.1"));
        assert!(!ticket_is_below("workspace.3", "workspace.3"));
    }
}
