// Native agent session identity and invocation timing captured beside usage.

fn accounting_duration_ms(
    started_at: std::time::SystemTime,
    ended_at: std::time::SystemTime,
) -> u64 {
    u64::try_from(ended_at.duration_since(started_at).unwrap_or_default().as_millis())
        .unwrap_or(u64::MAX)
}

fn capture_cli_session_from_output(capture: &AgentUsageCapture, line: &str) {
    // This state is independent of the usage JSONL because cumulative Claude
    // stream results replace that file. §FS-rhei-cost-accounting.3.4
    // Each typed event replaces the last, so the latest id wins. §FS-rhei-cost-accounting.3.4.2
    if let Some(session) = extract_cli_session_from_output_line(capture.extractor, line) {
        if let Ok(mut observed) = capture.cli_session.lock() {
            *observed = Some(session);
        }
    }
}

/// The native session id one typed event of the extractor's stream names, read
/// only from the events §FS-rhei-cost-accounting.3.4.2 lists. Claude Code names
/// it in the `system`/`init` event that opens a turn as well as in the `result`
/// that closes it, so a turn cut off before `result` still has one.
fn extract_cli_session_from_output_line(
    extractor: AgentUsageExtractor,
    line: &str,
) -> Option<AccountingCliSession> {
    let value = serde_json::from_str::<serde_json::Value>(line).ok()?;
    let object = value.as_object()?;
    let event = object.get("type").and_then(serde_json::Value::as_str);
    let id = match extractor {
        AgentUsageExtractor::Claude if event == Some("result") || is_claude_init(object) => {
            object.get("session_id").and_then(serde_json::Value::as_str)
        }
        AgentUsageExtractor::Codex if event == Some("thread.started") => {
            object.get("thread_id").and_then(serde_json::Value::as_str)
        }
        AgentUsageExtractor::Pi if event == Some("session") => {
            object.get("id").and_then(serde_json::Value::as_str)
        }
        _ => None,
    }?;
    if id.is_empty() {
        return None;
    }
    Some(AccountingCliSession { id: id.to_string(), store_path: None })
}

/// Claude Code's `{"type":"system","subtype":"init"}` event; its other `system`
/// events (`api_retry`, `compact_boundary`, ...) name no session for the record.
fn is_claude_init(object: &serde_json::Map<String, serde_json::Value>) -> bool {
    object.get("type").and_then(serde_json::Value::as_str) == Some("system")
        && object.get("subtype").and_then(serde_json::Value::as_str) == Some("init")
}
