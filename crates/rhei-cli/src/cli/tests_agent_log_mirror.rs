// The intervention mirror against storage that refuses it: the delivery
// stands and is retained, and the one warning never makes the thread that
// delivered wait on the run's diagnostics. A child of the writer's tests, whose
// harness and scripted storage it shares.

// §FS-rhei-agent-log-failure.3 §FS-rhei-agent-log-failure.6

mod mirror {
    use super::*;

    /// The mirror writes through the invocation's writer: a healthy one lands
    /// inline, a refused one leaves a gap, and both deliveries stand and are
    /// retained. §FS-rhei-agent-log-failure.6 §FS-rhei-evidence.5.4
    #[test]
    fn an_intervention_mirror_goes_through_the_writer_and_stays_delivered() {
        let harness = Harness::new();
        let (sink, agent) = intervene_on(&harness.log, harness.dir.path());
        rhei_tui::InterveneSink::deliver(&*sink, Some("plan.1"), Some(0), "first")
            .expect("delivered and mirrored");
        harness.storage().full = true;
        rhei_tui::InterveneSink::deliver(&*sink, Some("plan.1"), Some(0), "second")
            .expect("delivered though its mirror is refused");
        harness.storage().full = false;
        harness.log.write(b"after\n");

        let delivered = sink.unregister("plan.1", 0);
        let messages: Vec<_> =
            delivered.iter().map(|d| (d.message.as_str(), d.outcome.as_str())).collect();
        assert_eq!(messages, [("first", "delivered"), ("second", "delivered")]);
        let text = harness.text();
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{text}");
        assert!(lines[0].starts_with("[intervene ") && lines[0].ends_with("] first"), "{text}");
        assert_eq!(&lines[1..], [AGENT_LOG_GAP_MARKER, "after"]);
        // The mirror's warning is said off the delivering thread; wait for it as the footer does.
        harness.log.say_handed_off();
        assert_eq!(harness.warnings().len(), 1);
        let journal = fs::read_to_string(harness.dir.path().join("interventions.log")).unwrap();
        assert_eq!(journal.matches("outcome=delivered").count(), 2, "{journal}");
        agent.join().unwrap();
    }

    /// A first failure at the mirror is warned about without the delivering
    /// thread waiting on the run's diagnostics: under the TUI that thread is
    /// the render thread, the one receiver of the bounded channel a warning is
    /// sent on, so a full channel would wait on itself. The warning still
    /// arrives, once, and the delivery stands. §FS-rhei-agent-log-failure.3
    /// §FS-rhei-agent-log-failure.6
    #[test]
    fn a_refused_mirror_warns_without_waiting_on_the_thread_that_delivered_it() {
        // The run's diagnostics as the TUI carries a warning: a blocking send
        // on a bounded channel, already full, whose receiver delivers.
        let (diagnostics, journal) = crossbeam_channel::bounded::<String>(1);
        diagnostics.send("an output flood filled the channel".to_string()).unwrap();
        let harness = Harness::warning_into(move |text| {
            let _ = diagnostics.send(text);
        });
        harness.storage().full = true;
        let (sink, agent) = intervene_on(&harness.log, harness.dir.path());
        let (returned, delivery) = std::sync::mpsc::channel();
        let render = {
            let sink = sink.clone();
            std::thread::spawn(move || {
                let delivered =
                    rhei_tui::InterveneSink::deliver(&*sink, Some("plan.1"), Some(0), "steer");
                returned.send(delivered).unwrap();
                // Back to draining its channel, as the render loop goes.
                let flood = journal.recv_timeout(FIXTURE_MARGIN);
                let warning = journal.recv_timeout(FIXTURE_MARGIN);
                (journal, flood, warning)
            })
        };
        delivery
            .recv_timeout(FIXTURE_MARGIN)
            .expect("deliver returned while the channel its warning goes to stayed full")
            .expect("a refused mirror does not undo the delivery");
        let (journal, flood, warning) = render.join().unwrap();
        assert_eq!(flood.as_deref(), Ok("an output flood filled the channel"));
        let warning = warning.expect("the mirror's warning reached the run's diagnostics");
        let path = harness.path.display().to_string();
        for named in ["plan.1", path.as_str(), "no space left on the log's storage"] {
            assert!(warning.contains(named), "the warning names {named:?}: {warning}");
        }
        // The footer is refused too, and waits for the mirror's warning: none follows it.
        harness.log.finish(FOOTER);
        assert!(journal.try_recv().is_err(), "one warning for the invocation");
        let delivered = sink.unregister("plan.1", 0);
        assert_eq!(delivered.len(), 1);
        assert_eq!(delivered[0].outcome, "delivered");
        agent.join().unwrap();
    }
}
