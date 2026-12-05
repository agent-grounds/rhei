// §FS-rhei-run.3.9: the stream's last error text, by family, folded and capped.
mod agent_stream_error_text {
    use super::*;
    use serde_json::json;

    fn stdout(events: &[serde_json::Value]) -> Vec<(rhei_tui::AgentStream, String)> {
        events.iter().map(|event| (rhei_tui::AgentStream::Stdout, event.to_string())).collect()
    }

    #[test]
    fn codex_quotes_the_last_failure_and_skips_item_errors() {
        let lines = stdout(&[
            json!({"type": "item.completed", "item": {"type": "error", "message": "an item"}}),
            json!({"type": "error", "message": "first"}),
            json!({"type": "turn.failed", "error": {"message": "at capacity"}}),
        ]);
        assert_eq!(agent_stream_error_text("codex", &lines).as_deref(), Some("at capacity"));
    }

    #[test]
    fn pi_quotes_its_final_error() {
        let lines = stdout(&[
            json!({"type": "auto_retry_end", "success": false, "finalError": "fetch\nfailed"}),
        ]);
        assert_eq!(agent_stream_error_text("pi", &lines).as_deref(), Some("fetch failed"));
    }

    #[test]
    fn stderr_another_family_and_no_error_quote_nothing() {
        let error = json!({"type": "error", "message": "at capacity"});
        let stderr = vec![(rhei_tui::AgentStream::Stderr, error.to_string())];
        assert_eq!(agent_stream_error_text("codex", &stderr), None);
        assert_eq!(agent_stream_error_text("claude-code", &stdout(&[error])), None);
        assert_eq!(agent_stream_error_text("codex", &stdout(&[json!({"type": "turn.started"})])), None);
    }

    #[test]
    fn a_long_text_is_capped_with_an_ellipsis() {
        let folded = fold_stream_error_text(&"x".repeat(1000)).expect("text");
        assert_eq!(folded.chars().count(), STREAM_ERROR_TEXT_CAP + 1);
        assert!(folded.ends_with('…'));
        assert_eq!(fold_stream_error_text(" \n "), None);
    }
}
