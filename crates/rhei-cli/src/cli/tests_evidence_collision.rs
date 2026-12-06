// A start record that cannot be created: a key some record already holds is a
// collision of two identities, which is not a write failure and must not be
// told as one; a store that cannot be written still is. Both refuse launch.

// §FS-rhei-evidence.3.3

mod evidence_collision {
    use super::super::*;

    fn run_in(root: &Path) -> Arc<EvidenceRun> {
        Arc::new(EvidenceRun::new(
            root,
            "run-1",
            "2026-12-06T00:00:00Z",
            &rhei_tui::RunProvenance::default(),
            RheiSettings::default(),
        ))
    }

    const ID: &str = "plan.1::review::mock::visit-1::run-run-1::move-0::attempt-1";

    fn publish(run: Arc<EvidenceRun>) -> MietteResult<EvidenceInvocation> {
        let record = serde_json::json!({ "task_id": "plan.1", "state": "review" });
        EvidenceInvocation::publish(run, "agent", "invocation_id", ID.to_string(), record)
    }

    /// The text a reader is given: the message and its help.
    fn told(err: &miette::Report) -> (String, String) {
        (err.to_string(), err.help().map(|help| help.to_string()).unwrap_or_default())
    }

    #[test]
    #[ignore = "red until #837: an existing start record is told as a writability problem; implement removes this"]
    fn a_start_record_whose_key_is_taken_is_a_collision_not_a_write_failure() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let run = run_in(dir.path());
        let taken = run.run_dir().join(format!("{}.start.json", evidence_key(ID)));
        fs::create_dir_all(taken.parent().expect("run dir")).expect("run dir");
        fs::write(&taken, b"{\"first\":true}\n").expect("the first record");

        let err = publish(run).err().expect("a taken key refuses the launch");
        let (message, help) = told(&err);
        assert_eq!(fs::read(&taken).expect("kept"), b"{\"first\":true}\n", "the first record is kept");
        assert!(message.contains(&taken.display().to_string()), "names the record: {message}");
        assert!(
            !help.contains("writable") && !message.contains("writable"),
            "a taken key is not a permission problem:\n{message}\nhelp: {help}"
        );
        assert!(
            format!("{message} {help}").contains("already"),
            "says the record already exists:\n{message}\nhelp: {help}"
        );
        for advice in ["delete", "remove"] {
            assert!(!help.contains(advice), "never advises deleting evidence: {help}");
        }
    }

    #[test]
    fn a_store_that_cannot_be_written_still_says_so() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let run = run_in(dir.path());
        let runs = run.run_dir().parent().expect("runs").to_path_buf();
        fs::create_dir_all(runs.parent().expect("evidence")).expect("evidence dir");
        fs::write(&runs, b"not a directory").expect("block the store");

        let err = publish(run).err().expect("an unwritable store refuses the launch");
        let (message, help) = told(&err);
        assert!(message.contains("refusing to start agent"), "{message}");
        assert!(help.contains("writable"), "names the store's writability: {help}");
    }
}
