mod provider_unavailable_codex {
    use super::*;
    use serde_json::json;

    /// Codex's fixed text for its `ServerOverloaded` error.
    const CAPACITY: &str = "Selected model is at capacity. Please try a different model.";

    fn status(code: i32) -> std::process::ExitStatus {
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(code << 8)
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(code as u32)
        }
    }

    fn resolved(target: &str) -> ResolvedAgent {
        let settings = RheiSettings { agents: built_in_agents(), ..RheiSettings::default() };
        resolve_target_agent(target, None, &settings).expect("built-in target")
    }

    fn codex() -> ResolvedAgent {
        resolved("codex:openai:gpt-6.1-sol")
    }

    fn observed() -> std::time::SystemTime {
        std::time::UNIX_EPOCH + Duration::from_millis(1_789_579_200_500)
    }

    /// A stream kept with the e2e tests, in codex-cli 0.159.3's `exec --json` shapes.
    fn fixture(name: &str) -> Vec<serde_json::Value> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/e2e/fixtures/provider_unavailable_codex")
            .join(format!("{name}.jsonl"));
        let raw = fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
        raw.lines().map(|line| serde_json::from_str(line).expect("a JSON event")).collect()
    }

    fn stdout(events: &[serde_json::Value]) -> Vec<(rhei_tui::AgentStream, String)> {
        events.iter().map(|event| (rhei_tui::AgentStream::Stdout, event.to_string())).collect()
    }

    fn classify(resolved: &ResolvedAgent, events: &[serde_json::Value]) -> Option<ProviderUnavailable> {
        classify_provider_unavailable(resolved, status(1), false, false, &stdout(events), observed())
    }

    fn error(message: &str) -> serde_json::Value {
        json!({"type": "error", "message": message})
    }

    fn turn_failed(message: &str) -> serde_json::Value {
        json!({"type": "turn.failed", "error": {"message": message}})
    }

    fn item(kind: &str) -> serde_json::Value {
        json!({"type": "item.completed", "item": {"id": "item_0", "type": kind}})
    }

    /// The turn turned away at capacity, nothing before it.
    fn at_capacity() -> Vec<serde_json::Value> {
        vec![json!({"type": "turn.started"}), error(CAPACITY), turn_failed(CAPACITY)]
    }

    /// `before` and then the capacity ending.
    fn after(before: Vec<serde_json::Value>) -> Vec<serde_json::Value> {
        let mut events = before;
        events.extend(at_capacity());
        events
    }

    /// Both captured shapes - after work, and before any answer - are
    /// recognized with the sentence as the signal and the wait keyed on the
    /// agent and the provider the target names. §FS-rhei-provider-unavailability.4
    #[test]
    #[ignore = "red until #816: classify_provider_unavailable returns None for every codex \
                session; implement removes this"]
    fn codex_at_capacity_is_recognized_with_its_sentence() {
        let answered = classify(&codex(), &fixture("capacity-answered")).expect("after work");
        assert_eq!((answered.family, answered.signal.as_str(), answered.answered), ("codex", CAPACITY, true));
        assert_eq!(
            answered.identity,
            ProviderIdentity { agent: "codex".to_string(), provider: "openai".to_string() }
        );
        let unanswered = classify(&codex(), &fixture("capacity-unanswered")).expect("before any answer");
        assert_eq!((unanswered.signal.as_str(), unanswered.answered), (CAPACITY, false));
    }

    /// The last `error` event decides: a reconnect notice the session survived
    /// before it does not hide the sentence, and `turn.failed` is not required.
    /// §FS-rhei-provider-unavailability.4
    #[test]
    #[ignore = "red until #816: classify_provider_unavailable returns None for every codex \
                session; implement removes this"]
    fn the_last_error_event_decides() {
        let reconnected = after(vec![error("Reconnecting... 1/5")]);
        assert_eq!(classify(&codex(), &reconnected).expect("recognized").signal, CAPACITY);
        let no_turn_failed = [error(CAPACITY)];
        assert!(classify(&codex(), &no_turn_failed).is_some(), "turn.failed is not read");
    }

    /// Every completed item the model produced is an answer; Codex's own `error`
    /// item is not. §FS-rhei-provider-unavailability.3
    #[test]
    #[ignore = "red until #816: classify_provider_unavailable returns None for every codex \
                session; implement removes this"]
    fn only_an_item_the_model_produced_is_an_answer() {
        for kind in ["agent_message", "reasoning", "command_execution", "file_change", "mcp_tool_call"] {
            let verdict = classify(&codex(), &after(vec![item(kind)])).unwrap_or_else(|| panic!("{kind}"));
            assert!(verdict.answered, "{kind} is the model's");
        }
        let notice = classify(&codex(), &after(vec![item("error")])).expect("recognized");
        assert!(!notice.answered, "an error item is Codex's notice, not an answer");
        let started = json!({"type": "item.started", "item": {"id": "item_1", "type": "command_execution"}});
        assert!(!classify(&codex(), &after(vec![started])).expect("recognized").answered, "not completed");
    }

    /// Only the whole sentence, case and all, in the last `error` event: a
    /// prefix, a suffix, a second line, another case, a later different error,
    /// a reconnect notice alone, and the sentence only in `turn.failed` are not
    /// recognized. §FS-rhei-provider-unavailability.4
    #[test]
    fn a_near_miss_of_the_sentence_is_not_recognized() {
        let messages = [
            format!("Error: {CAPACITY}"),
            format!("{CAPACITY} Retry later."),
            format!("{CAPACITY}\nRetry later."),
            format!(" {CAPACITY}"),
            CAPACITY.to_lowercase(),
            "Selected model is at capacity.".to_string(),
            "Reconnecting... 1/5".to_string(),
        ];
        for message in messages {
            let events = [error(&message), turn_failed(&message)];
            assert_eq!(classify(&codex(), &events), None, "{message:?}");
        }
        let later = [error(CAPACITY), error("stream disconnected before completion")];
        assert_eq!(classify(&codex(), &later), None, "a later different error");
        assert_eq!(classify(&codex(), &[turn_failed(CAPACITY)]), None, "turn.failed alone");
        let not_text = [json!({"type": "error", "message": [CAPACITY]})];
        assert_eq!(classify(&codex(), &not_text), None, "a message that is not text");
    }

    /// Note 5 of the approval: a session in which the model produced something
    /// after the notice was not ended by it; Codex's own `error` item after it
    /// changes nothing. §FS-rhei-provider-unavailability.4
    #[test]
    fn a_completed_answer_after_the_capacity_event_is_not_recognized() {
        let mut answered_after = at_capacity();
        answered_after.insert(2, item("agent_message"));
        assert_eq!(classify(&codex(), &answered_after), None);
    }

    /// Exit 0, a timeout, an interruption, no provider, another family, and
    /// stderr or plain stdout are not Codex at capacity. §FS-rhei-provider-unavailability.4
    #[test]
    fn only_a_codex_non_zero_exit_with_a_provider_is_recognized() {
        let lines = stdout(&fixture("capacity-answered"));
        let at = observed();
        let classify_with = |resolved: &ResolvedAgent, code, timed_out, interrupted| {
            classify_provider_unavailable(resolved, status(code), timed_out, interrupted, &lines, at)
        };
        assert_eq!(classify_with(&codex(), 0, false, false), None, "exit 0");
        assert_eq!(classify_with(&codex(), 143, true, false), None, "timed out");
        assert_eq!(classify_with(&codex(), 130, false, true), None, "interrupted");
        assert_eq!(classify_with(&resolved("codex:gpt-6.1-sol"), 1, false, false), None, "no provider");
        let claude = resolved("claude-code:anthropic:claude-sonnet-4-6");
        assert_eq!(classify_with(&claude, 1, false, false), None, "another family");
        let stderr: Vec<_> =
            lines.iter().map(|(_, line)| (rhei_tui::AgentStream::Stderr, line.clone())).collect();
        assert_eq!(classify_provider_unavailable(&codex(), status(1), false, false, &stderr, at), None);
        let plain = [(rhei_tui::AgentStream::Stdout, CAPACITY.to_string())];
        assert_eq!(classify_provider_unavailable(&codex(), status(1), false, false, &plain, at), None);
    }
}
