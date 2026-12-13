// Deliveries the test answers as the agent's stdin writer would.

/// A delivery waits for its writer's acknowledgement, so it runs on a thread of
/// its own, as the control server's request handler does, and the test plays the
/// writer: it waits for the write itself, answers it, then waits for what the
/// delivery reports. No timer races the delivery (agent-grounds/rhei#872), and
/// each wait is bounded by the binary's one margin (§REQ-cross-platform.8), so a
/// lost write or acknowledgement fails the test instead of hanging the suite.
struct BackgroundDelivery {
    done: std::sync::mpsc::Receiver<Result<(), String>>,
    thread: std::thread::JoinHandle<()>,
}

impl BackgroundDelivery {
    fn start(
        sink: &Arc<RunInterveneSink>,
        task_id: Option<&str>,
        slot: Option<rhei_tui::Slot>,
        message: &str,
    ) -> Self {
        let (done_tx, done) = channel();
        let (sink, task_id, message) = (sink.clone(), task_id.map(str::to_string), message.to_string());
        let thread = std::thread::spawn(move || {
            let result = rhei_tui::InterveneSink::deliver(&*sink, task_id.as_deref(), slot, &message);
            let _ = done_tx.send(result);
        });
        Self { done, thread }
    }

    fn result(self) -> Result<(), String> {
        let result = self
            .done
            .recv_timeout(crate::tests::FIXTURE_MARGIN)
            .expect("the delivery returns once its write is answered");
        self.thread.join().expect("delivery thread");
        result
    }
}

fn next_write(rx: &std::sync::mpsc::Receiver<InterveneWrite>) -> InterveneWrite {
    rx.recv_timeout(crate::tests::FIXTURE_MARGIN).expect("the delivery reaches the writer")
}

#[test]
fn unregister_removes_only_the_finished_slot_for_a_task() {
    let sink = Arc::new(RunInterveneSink::new(std::env::temp_dir()));
    let (first_target, first_rx) = fake_target("1", 0, "first");
    let (second_target, second_rx) = fake_target("1", 1, "second");

    {
        let mut targets = sink.targets.lock().expect("targets lock");
        targets.insert(InterveneKey { task_id: "1".to_string(), slot: 0 }, first_target);
        targets.insert(InterveneKey { task_id: "1".to_string(), slot: 1 }, second_target);
    }

    sink.unregister("1", 0);
    let delivery = BackgroundDelivery::start(&sink, Some("1"), None, "still running");
    let write = next_write(&second_rx);
    assert_eq!(write.bytes, b"still running\n".to_vec());
    write.ack.send(Ok(())).expect("ack write");
    delivery.result().expect("deliver to remaining slot");

    assert!(matches!(
        first_rx.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Empty | std::sync::mpsc::TryRecvError::Disconnected)
    ));
}

#[test]
fn delivery_waits_for_writer_ack_before_reporting_success() {
    let sink = Arc::new(RunInterveneSink::new(std::env::temp_dir()));
    let (target, rx) = fake_target("1", 0, "write-failure");

    {
        let mut targets = sink.targets.lock().expect("targets lock");
        targets.insert(InterveneKey { task_id: "1".to_string(), slot: 0 }, target);
    }

    let delivery = BackgroundDelivery::start(&sink, Some("1"), Some(0), "closed");
    let write = next_write(&rx);
    assert_eq!(write.bytes, b"closed\n".to_vec());
    write.ack.send(Err("broken pipe".to_string())).expect("ack write failure");
    let err = delivery.result().expect_err("write failure must be reported");

    assert!(err.contains("stdin is closed"));
}

/// A writer that stops with the write still queued behind it, as one does after
/// an earlier failed write, fails that delivery at once rather than leaving it
/// to wait for exit, and retains nothing. §FS-rhei-evidence.5.4
#[test]
fn a_write_queued_to_a_stopped_writer_fails_its_delivery_at_once() {
    let sink = Arc::new(RunInterveneSink::new(std::env::temp_dir()));
    let (target, rx) = fake_target("1", 0, "stopped-writer");
    let writer = target.writer.clone();

    {
        let mut targets = sink.targets.lock().expect("targets lock");
        targets.insert(InterveneKey { task_id: "1".to_string(), slot: 0 }, target);
    }

    let delivery = BackgroundDelivery::start(&sink, Some("1"), Some(0), "queued");
    // One critical section sets the pending acknowledgement and queues the
    // write, so a pending one means the write is in the channel.
    let deadline = std::time::Instant::now() + crate::tests::FIXTURE_MARGIN;
    while writer.lock().expect("writer state").pending.is_none() {
        assert!(std::time::Instant::now() < deadline, "the delivery never queued its write");
        std::thread::sleep(Duration::from_millis(1));
    }
    drop(rx);
    let err = delivery.result().expect_err("a write nothing will answer must fail");

    assert!(err.contains("stdin is closed"));
    assert!(sink.unregister("1", 0).is_empty(), "a failed write is not a delivered intervention");
}

#[test]
fn claude_stream_json_targets_receive_json_intervention_messages() {
    let sink = Arc::new(RunInterveneSink::new(std::env::temp_dir()));
    let (target, rx) =
        fake_target_with_format("1", 0, "claude-json", AgentStdinFormat::ClaudeCodeStreamJson);

    {
        let mut targets = sink.targets.lock().expect("targets lock");
        targets.insert(InterveneKey { task_id: "1".to_string(), slot: 0 }, target);
    }

    let delivery = BackgroundDelivery::start(&sink, Some("1"), Some(0), "hello claude");
    let write = next_write(&rx);
    let line = String::from_utf8(write.bytes).expect("utf8 json line");
    let json: serde_json::Value = serde_json::from_str(line.trim_end()).expect("valid stream-json message");
    assert_eq!(json["type"], "user");
    assert_eq!(json["message"]["role"], "user");
    assert_eq!(json["message"]["content"][0]["text"], "hello claude");
    write.ack.send(Ok(())).expect("ack write");
    delivery.result().expect("deliver stream-json message");
}
