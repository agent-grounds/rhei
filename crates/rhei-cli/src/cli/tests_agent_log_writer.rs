// The invocation's one log writer against storage a test scripts: refusals, a
// write cut short, a refused flush. Portable: nothing is intercepted, so every
// platform runs it; the Linux e2e tests prove the same at the syscall.

// §FS-rhei-agent-log-failure §REQ-cross-platform.3

mod agent_log_writer_tests {
    use super::super::*;
    use super::FIXTURE_MARGIN;
    use std::io::Cursor;

    /// The log's storage: it lands what it is not told to refuse.
    struct Storage {
        file: fs::File,
        /// Refuse every write until freed.
        full: bool,
        /// Refuse this many more writes, then accept again.
        refuse_next: usize,
        /// Land at most this many bytes of the next write: a disk filling up.
        cut_next: Option<usize>,
        /// Refuse the next flush.
        refuse_flush: bool,
        /// How many writes were refused.
        refusals: usize,
    }

    struct StorageSink(Arc<Mutex<Storage>>);

    impl std::io::Write for StorageSink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            let mut storage = self.0.lock().unwrap();
            if let Some(cut) = storage.cut_next.take() {
                let cut = cut.min(buf.len());
                storage.file.write_all(&buf[..cut])?;
                return Ok(cut);
            }
            if storage.full || storage.refuse_next > 0 {
                storage.refuse_next = storage.refuse_next.saturating_sub(1);
                storage.refusals += 1;
                return Err(std::io::Error::other("no space left on the log's storage"));
            }
            storage.file.write_all(buf)?;
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            let mut storage = self.0.lock().unwrap();
            if std::mem::take(&mut storage.refuse_flush) {
                return Err(std::io::Error::other("the log's storage refused a flush"));
            }
            Ok(())
        }
    }

    /// One invocation's log on scripted storage, and the warnings it gave.
    struct Harness {
        dir: tempfile::TempDir,
        path: PathBuf,
        storage: Arc<Mutex<Storage>>,
        warnings: Arc<Mutex<Vec<String>>>,
        log: Arc<AgentLog>,
    }

    impl Harness {
        fn new() -> Self {
            let warnings = Arc::new(Mutex::new(Vec::new()));
            let recorded = warnings.clone();
            let mut harness = Self::warning_into(move |text| recorded.lock().unwrap().push(text));
            harness.warnings = warnings;
            harness
        }

        /// A log whose warnings go to `warn` rather than to the recorder.
        fn warning_into(warn: impl Fn(String) + Send + Sync + 'static) -> Self {
            let dir = tempfile::tempdir().expect("log directory");
            let path = dir.path().join("task-plan.1-work.log");
            let storage = Arc::new(Mutex::new(Storage {
                file: fs::File::create(&path).expect("log file"),
                full: false,
                refuse_next: 0,
                cut_next: None,
                refuse_flush: false,
                refusals: 0,
            }));
            let log = Arc::new(AgentLog::with_sink(
                Box::new(StorageSink(storage.clone())),
                &path,
                "plan.1",
                warn,
            ));
            Self { dir, path, storage, warnings: Arc::new(Mutex::new(Vec::new())), log }
        }

        fn storage(&self) -> std::sync::MutexGuard<'_, Storage> {
            self.storage.lock().unwrap()
        }

        fn text(&self) -> String {
            fs::read_to_string(&self.path).expect("read the log")
        }

        fn warnings(&self) -> Vec<String> {
            self.warnings.lock().unwrap().clone()
        }

        /// A reader's lines for `stream`, sharing this log, with a recorder.
        fn lines(&self, stream: rhei_tui::AgentStream, events: &Arc<LiveEvents>) -> AgentOutputLines {
            AgentOutputLines {
                stream,
                log: self.log.clone(),
                sink: events.clone(),
                slot: 0,
                task_id: "plan.1".to_string(),
                usage_capture: None,
                captured_lines: Arc::new(Mutex::new(Vec::new())),
            }
        }
    }

    #[derive(Default)]
    struct LiveEvents(Mutex<Vec<rhei_tui::RunEvent>>);

    impl rhei_tui::EventSink for LiveEvents {
        fn emit(&self, event: rhei_tui::RunEvent) {
            self.0.lock().unwrap().push(event);
        }
    }

    impl LiveEvents {
        fn output(&self) -> Vec<String> {
            let events = self.0.lock().unwrap();
            events
                .iter()
                .filter_map(|event| match event {
                    rhei_tui::RunEvent::AgentOutput { line, .. } => Some(line.clone()),
                    _ => None,
                })
                .collect()
        }
    }

    /// Reads `bytes` the way a stream's reader reads its pipe.
    fn read(lines: &AgentOutputLines, bytes: &str) {
        let drain = AgentOutputDrain::default();
        read_agent_output(Cursor::new(bytes.as_bytes().to_vec()), lines, &drain)
            .expect("a refused log write ends no reader");
    }

    const FOOTER: &str = "\n=== exit ===\ncode: 0\n===\n";

    fn gap() -> String {
        format!("{AGENT_LOG_GAP_MARKER}\n")
    }

    fn note() -> String {
        format!("\n{AGENT_LOG_INCOMPLETE_NOTE}\n")
    }

    /// Registers `log` for intervention on a writer that acknowledges each
    /// write, as an agent reading its stdin does.
    fn intervene_on(log: &Arc<AgentLog>, runtime: &Path) -> (Arc<RunInterveneSink>, std::thread::JoinHandle<()>) {
        let sink = Arc::new(RunInterveneSink::new(runtime.to_path_buf()));
        let (tx, rx) = std::sync::mpsc::channel::<InterveneWrite>();
        let target = InterveneTarget {
            task_id: "plan.1".to_string(),
            stdin_tx: tx,
            log: log.clone(),
            slot: 0,
            state: "work".to_string(),
            stdin_format: AgentStdinFormat::PlainLine,
            delivered: Arc::new(Mutex::new(Some(Vec::new()))),
            writer: Arc::new(Mutex::new(InterveneWriterState::default())),
        };
        let key = InterveneKey { task_id: "plan.1".to_string(), slot: 0 };
        sink.targets.lock().unwrap().insert(key, target);
        let agent = std::thread::spawn(move || {
            while let Ok(write) = rx.recv_timeout(FIXTURE_MARGIN) {
                let _ = write.ack.send(Ok(()));
            }
        });
        (sink, agent)
    }

    /// Both streams, the mirror and the footer meet the refusal; the run hears
    /// of it once, naming the task, the log and the cause. Another invocation
    /// warns for itself. §FS-rhei-agent-log-failure.3
    #[test]
    fn one_warning_covers_both_streams_the_mirror_and_the_footer() {
        let harness = Harness::new();
        let events = Arc::new(LiveEvents::default());
        harness.storage().full = true;
        read(&harness.lines(rhei_tui::AgentStream::Stdout, &events), "out 1\nout 2\n");
        read(&harness.lines(rhei_tui::AgentStream::Stderr, &events), "err 1\nerr 2\n");
        let (sink, agent) = intervene_on(&harness.log, harness.dir.path());
        rhei_tui::InterveneSink::deliver(&*sink, Some("plan.1"), Some(0), "steer")
            .expect("a refused mirror does not undo the delivery");
        harness.log.finish(FOOTER);

        let warnings = harness.warnings();
        assert_eq!(warnings.len(), 1, "{warnings:#?}");
        let path = harness.path.display().to_string();
        for named in ["plan.1", path.as_str(), "no space left on the log's storage", "incomplete"] {
            assert!(warnings[0].contains(named), "the warning names {named:?}: {}", warnings[0]);
        }
        assert!(warnings[0].contains("resumes once writable storage is restored"));
        assert!(harness.storage().refusals >= 6, "each of them tried the log");

        let other = Harness::new();
        other.storage().full = true;
        other.log.write(b"lost\n");
        other.log.write(b"lost too\n");
        assert_eq!(other.warnings().len(), 1, "another invocation warns once for itself");
        assert_eq!(harness.warnings().len(), 1);
        assert_eq!(sink.unregister("plan.1", 0).len(), 1);
        agent.join().unwrap();
    }

    /// Runs of refused writes each leave one marker, and the note opens the
    /// footer however much succeeded since. §FS-rhei-agent-log-failure.4 .5
    #[test]
    fn repeated_refusals_leave_one_marker_for_each_run_of_lost_writes() {
        let harness = Harness::new();
        harness.log.write(b"before\n");
        harness.storage().full = true;
        for n in 1..=5 {
            harness.log.write(format!("lost {n}\n").as_bytes());
        }
        harness.storage().full = false;
        harness.log.write(b"after\n");
        harness.storage().refuse_next = 1;
        harness.log.write(b"lost again\n");
        harness.log.write(b"resumed\n");
        harness.log.finish(FOOTER);

        let expected =
            format!("before\n{}after\n{}resumed\n{}{FOOTER}", gap(), gap(), note());
        assert_eq!(harness.text(), expected);
        assert_eq!(harness.warnings().len(), 1);
    }

    /// A write storage cut short leaves its line ended before the marker; what
    /// it did not land is not written later. §FS-rhei-agent-log-failure.4
    #[test]
    fn a_line_cut_short_is_ended_before_the_marker() {
        let harness = Harness::new();
        harness.log.write(b"before\n");
        {
            let mut storage = harness.storage();
            storage.cut_next = Some(4);
            storage.full = true;
        }
        harness.log.write(b"partial line\n");
        harness.storage().full = false;
        harness.log.write(b"after\n");
        assert_eq!(harness.text(), format!("before\npart\n{}after\n", gap()));
        assert!(harness.log.incomplete());
    }

    /// A refused flush is a failed write: warned once, and marked, because what
    /// it held may not have reached storage. §FS-rhei-agent-log-failure.3
    #[test]
    fn a_refused_flush_counts_as_a_failed_write() {
        let harness = Harness::new();
        harness.storage().refuse_flush = true;
        harness.log.write(b"flushed?\n");
        assert!(harness.log.incomplete());
        harness.log.write(b"after\n");
        harness.log.finish(FOOTER);
        assert_eq!(harness.text(), format!("flushed?\n{}after\n{}{FOOTER}", gap(), note()));
        let warnings = harness.warnings();
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("refused a flush"), "{}", warnings[0]);
    }

    /// However much is lost, the writer holds nothing back to write later:
    /// each refused write tries storage and is gone. §FS-rhei-agent-log-failure.1
    #[test]
    fn the_writer_keeps_no_backlog_of_lost_output() {
        let harness = Harness::new();
        harness.storage().full = true;
        let line = format!("{}\n", "x".repeat(1023));
        for _ in 0..2048 {
            harness.log.write(line.as_bytes());
        }
        assert_eq!(harness.storage().refusals, 2048, "every write tried storage again");
        harness.storage().full = false;
        harness.log.write(b"after\n");
        assert_eq!(harness.text(), format!("{}after\n", gap()));
    }

    /// A marker storage cuts short is no marker: the gap stays pending, and the
    /// next write ends the cut line and writes it whole. §FS-rhei-agent-log-failure.4
    #[test]
    fn a_marker_cut_short_is_written_whole_on_a_fresh_line() {
        let harness = Harness::new();
        harness.log.write(b"before\n");
        harness.storage().full = true;
        harness.log.write(b"lost\n");
        harness.storage().cut_next = Some(10);
        harness.log.write(b"lost behind a cut marker\n");
        harness.storage().full = false;
        harness.log.write(b"after\n");
        let cut = &AGENT_LOG_GAP_MARKER[..10];
        assert_eq!(harness.text(), format!("before\n{cut}\n{}after\n", gap()));
    }

    /// Storage that never recovers keeps the marker and the note out too: the
    /// warning is what says the log is incomplete. §FS-rhei-agent-log-failure.6
    #[test]
    fn persistent_refusal_promises_neither_marker_nor_note() {
        let harness = Harness::new();
        harness.log.write(b"before\n");
        harness.storage().full = true;
        harness.log.write(b"lost\n");
        harness.log.finish(FOOTER);
        assert_eq!(harness.text(), "before\n");
        assert!(harness.log.incomplete());
        assert_eq!(harness.warnings().len(), 1);
        // The line, then the footer and its one further attempt.
        assert_eq!(harness.storage().refusals, 3);
    }

    /// A log that lost nothing is byte for byte what was written: no marker, no
    /// note. §FS-rhei-agent-log-failure.5
    #[test]
    fn a_log_that_lost_nothing_carries_no_annotation() {
        let harness = Harness::new();
        harness.log.write(b"one\n");
        harness.log.write(b"unterminated");
        harness.log.finish(FOOTER);
        assert_eq!(harness.text(), format!("one\nunterminated{FOOTER}"));
        assert!(!harness.log.incomplete());
        assert!(harness.warnings().is_empty());
    }

    /// Closes `harness`'s invocation as a spawn does, and reads back the spawn
    /// record and the evidence end record it wrote. Both must say the agent
    /// exited 0, and the end record must hash the bytes the log holds.
    fn close_and_check_both_records(harness: &Harness) {
        let plan = spawn_plan_for_test(&harness.path);
        let run = Arc::new(EvidenceRun::new(
            harness.dir.path(),
            "issue-780",
            "2026-12-02T00:00:00Z",
            &rhei_tui::RunProvenance::default(),
            RheiSettings::default(),
        ));
        let id = "issue-780-agent".to_string();
        let start = serde_json::json!({ "kind": "agent", "task_id": "plan.1" });
        let evidence = EvidenceInvocation::publish(run, "agent", "invocation_id", id, start)
            .expect("publish the start record");
        let end_path = evidence.start_path.with_file_name(
            evidence.start_path.file_name().unwrap().to_str().unwrap()
                .replace(".start.json", ".end.json"),
        );
        let ended = SpawnEnding {
            task_id: "plan.1",
            state_name: "work",
            kind: "agent",
            worker: "mock",
            started: "2026-12-02T00:00:00Z",
            ended: "2026-12-02T00:00:01Z",
            duration: "1s",
            code: Some(0),
            ending: "exited",
        };
        close_agent_invocation(&harness.log, &plan, ended, FOOTER, Some(evidence), Vec::new());

        let record: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&plan.record).expect("spawn record")).unwrap();
        assert_eq!((record["code"].as_i64(), record["ending"].as_str()), (Some(0), Some("exited")));
        let end: serde_json::Value =
            serde_json::from_slice(&fs::read(&end_path).expect("end record")).unwrap();
        let held = fs::read(&harness.path).unwrap();
        assert_eq!((end["exit_code"].as_i64(), end["ending"].as_str()), (Some(0), Some("exited")));
        assert_eq!(end["log"]["bytes"], held.len());
        assert_eq!(end["log"]["sha256"], sha256_hex(&held));
    }

    /// A footer storage took none of is attempted again, now opened by the
    /// note; the spawn record and the end record are written either way, and
    /// the end record hashes the log as it is. §FS-rhei-agent-log-failure.5
    /// §FS-rhei-agent-log-failure.6
    #[test]
    fn a_refused_footer_still_yields_the_note_and_both_records() {
        let harness = Harness::new();
        harness.log.write(b"work\n");
        harness.storage().refuse_next = 1;
        close_and_check_both_records(&harness);

        assert_eq!(harness.text(), format!("work\n{}{}{FOOTER}", gap(), note()));
        assert_eq!(harness.text().matches("=== exit ===").count(), 1);
        assert_eq!(harness.warnings().len(), 1);
    }

    /// A footer storage took part of stands as cut: nothing lost is written
    /// later, and no note may stand below an `=== exit ===`, so no marker, note
    /// or second footer follows it. Both records are still written.
    /// §FS-rhei-agent-log-failure.1 §FS-rhei-agent-log-failure.5 §FS-rhei-agent-log-failure.6
    #[test]
    fn a_footer_cut_short_stands_as_cut_with_one_exit_block() {
        let harness = Harness::new();
        harness.log.write(b"work\n");
        {
            let mut storage = harness.storage();
            storage.cut_next = Some(16);
            storage.refuse_next = 1;
        }
        close_and_check_both_records(&harness);

        let cut = &FOOTER[..16];
        assert_eq!(cut, "\n=== exit ===\nco");
        assert_eq!(harness.text(), format!("work\n{cut}"));
        assert_eq!(harness.text().matches("=== exit ===").count(), 1);
        assert_eq!(harness.warnings().len(), 1);
        assert_eq!(harness.storage().refusals, 1, "a cut footer is not attempted again");
    }

    /// Lines storage refused still reach provider recognition, the usage
    /// capture and the live events, and the marker and the note never do.
    /// §FS-rhei-agent-log-failure.2 §FS-rhei-agent-log-failure.5
    #[test]
    fn recognition_usage_and_live_events_see_every_line_and_no_annotation() {
        let harness = Harness::new();
        let events = Arc::new(LiveEvents::default());
        let usage_path = harness.dir.path().join("usage.jsonl");
        // Shared by both readers, as a spawn shares it. A Claude stdout carries
        // only stream-json; plain lines go to stderr, as the CLI's do.
        let captured = Arc::new(Mutex::new(Vec::new()));
        let mut stdout = harness.lines(rhei_tui::AgentStream::Stdout, &events);
        stdout.captured_lines = captured.clone();
        let mut stderr = harness.lines(rhei_tui::AgentStream::Stderr, &events);
        stderr.captured_lines = captured.clone();
        stdout.usage_capture = Some(AgentUsageCapture {
            extractor: AgentUsageExtractor::Claude,
            replace_usage_capture: false,
            path: usage_path.clone(),
            invocation_id: "plan.1::work::claude-code::visit-1".to_string(),
            task_id: "plan.1".to_string(),
            state: "work".to_string(),
            agent: "claude-code".to_string(),
            provider: Some("anthropic".to_string()),
            model: Some("claude-sonnet-4-6".to_string()),
            price_book: builtin_price_book(),
            slot: 0,
            cli_session: Arc::new(Mutex::new(None)),
        });
        let limit = "You've hit your session limit · resets 10:20pm (Europe/Zurich)";
        let result = serde_json::json!({
            "type": "result", "subtype": "success", "is_error": true, "result": limit,
            "usage": { "input_tokens": 3, "cache_creation_input_tokens": 0,
                       "cache_read_input_tokens": 0, "output_tokens": 5 }
        });
        harness.storage().full = true;
        read(&stdout, &format!("{result}\n"));
        read(&stderr, "refused on stderr\n");
        harness.storage().full = false;
        read(&stderr, "resumed\n");
        harness.log.finish(FOOTER);

        assert_eq!(events.output(), [limit, "refused on stderr", "resumed"]);
        let captured = captured.lock().unwrap().clone();
        let raw: Vec<_> = captured.iter().map(|(_, line)| line.as_str()).collect();
        assert_eq!(raw, [result.to_string().as_str(), "refused on stderr", "resumed"]);
        assert!(provider_limit_output_lines("claude-code", &captured).iter().any(|l| l == limit));
        assert!(matches!(
            extract_usage_from_capture(Some(&usage_path)),
            ExtractedUsageStatus::Measured(_)
        ));
        let usage = fs::read_to_string(&usage_path).unwrap_or_default();
        let seen = format!("{raw:?}{:?}{usage}", events.output());
        for annotation in [AGENT_LOG_GAP_MARKER, AGENT_LOG_INCOMPLETE_NOTE] {
            assert!(!seen.contains(annotation), "{annotation} is not agent output: {seen}");
            assert!(harness.text().contains(annotation), "but the log carries it");
        }
    }

    /// A pipe that cannot be read still ends its reader as an error of the
    /// invocation, told apart from a refused log write. §FS-rhei-agent-log-failure.7
    #[test]
    fn a_failed_pipe_read_is_still_an_error() {
        struct BrokenPipe;
        impl std::io::Read for BrokenPipe {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("the pipe broke"))
            }
        }
        impl AgentOutputSource for BrokenPipe {}

        let harness = Harness::new();
        let events = Arc::new(LiveEvents::default());
        let reader = spawn_agent_output_reader(
            BrokenPipe,
            rhei_tui::AgentStream::Stdout,
            harness.log.clone(),
            events,
            0,
            "plan.1".to_string(),
            None,
            Arc::new(Mutex::new(Vec::new())),
        );
        let err = drain_agent_output_reader(reader, rhei_tui::AgentStream::Stdout)
            .expect_err("a failed read is an error");
        assert!(err.to_string().contains("failed to read agent stdout: the pipe broke"), "{err}");
        assert!(harness.warnings().is_empty(), "no log write failed");
    }

    include!("tests_agent_log_mirror.rs");
}
