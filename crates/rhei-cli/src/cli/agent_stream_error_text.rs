// The last error text an agent's own stream carried, by family, for the line
// that reports an exit nothing recognized.
//
// Its own part because it decides nothing: each family's error event is read by
// the same extractor its session report or provider verdict reads, and the text
// is only ever quoted, never matched.

// §FS-rhei-run.3.9

/// The longest quote, in characters, before it is cut with an ellipsis.
const STREAM_ERROR_TEXT_CAP: usize = 300;

/// Codex's message on a `turn.failed` or top-level `error` event: the nested
/// `error.message`, else the event's own `message`. §FS-rhei-session-reports.5
fn codex_failure_message(event: &serde_json::Value) -> Option<&str> {
    event
        .get("error")
        .and_then(|e| e.get("message"))
        .or_else(|| event.get("message"))
        .and_then(serde_json::Value::as_str)
        .filter(|message| !message.is_empty())
}

/// The text of a Claude Code `is_api_error_message` event, its text blocks
/// joined; `None` for any other event or one that carried no text.
/// §FS-rhei-provider-unavailability.2
fn claude_code_api_error_text(event: &serde_json::Value) -> Option<String> {
    if event["type"] != "assistant" || event["is_api_error_message"] != true {
        return None;
    }
    let text: Vec<&str> = event["message"]["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|block| block["text"].as_str())
        .collect();
    (!text.is_empty()).then(|| text.join(" "))
}

/// The last error text the family's own events in the stdout capture carried:
/// Codex's `error` or `turn.failed` message, Claude Code's
/// `is_api_error_message` text, pi's `finalError`. Folded onto one line and
/// capped; `None` when the stream carried none. Display only. §FS-rhei-run.3.9
fn agent_stream_error_text(
    family: &str,
    captured_lines: &[(rhei_tui::AgentStream, String)],
) -> Option<String> {
    let events = captured_lines
        .iter()
        .filter(|(stream, _)| *stream == rhei_tui::AgentStream::Stdout)
        .filter_map(|(_, line)| serde_json::from_str::<serde_json::Value>(line.trim()).ok());
    let text = events
        .filter_map(|event| match family {
            "codex" => match event["type"].as_str() {
                Some("turn.failed" | "error") => codex_failure_message(&event).map(str::to_string),
                _ => None,
            },
            "claude-code" => claude_code_api_error_text(&event),
            "pi" if event["type"] == "auto_retry_end" => {
                event["finalError"].as_str().map(str::to_string)
            }
            _ => None,
        })
        .last()?;
    fold_stream_error_text(&text)
}

/// One line, whitespace collapsed, at most [`STREAM_ERROR_TEXT_CAP`]
/// characters. §FS-rhei-run.3.9
fn fold_stream_error_text(text: &str) -> Option<String> {
    let folded = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if folded.is_empty() {
        return None;
    }
    if folded.chars().count() <= STREAM_ERROR_TEXT_CAP {
        return Some(folded);
    }
    let cut: String = folded.chars().take(STREAM_ERROR_TEXT_CAP).collect();
    Some(format!("{}…", cut.trim_end()))
}

/// What the exit lines append for the quote: `: <text>`, or nothing, so a
/// stream with no error text leaves them as they were. §FS-rhei-run.3.9
fn stream_error_suffix(text: Option<&str>) -> String {
    text.map(|text| format!(": {text}")).unwrap_or_default()
}

/// The separator before the abort's `--continue-on-error` advice: the advice
/// moves to its own line once a quote ends the first. §FS-rhei-run.3.9
fn stream_error_advice_separator(text: Option<&str>) -> &'static str {
    if text.is_some() { "\n" } else { ". " }
}
