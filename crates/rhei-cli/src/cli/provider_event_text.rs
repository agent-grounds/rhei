// The text recognition reads from an agent's stdout JSON events: Claude Code's
// `result` and Codex's `error` message, decoded into the logical lines the
// refusal's whole-line grammars test, and Codex's message alone for its
// capacity verdict.
//
// Its own part because both recognizers read it: a refusal and an
// unavailability must decode the same event the same way, so the decoding
// belongs to neither of them.

// §AR-source-file-size.3 §FS-rhei-agents.2.3 §FS-rhei-provider-unavailability.4

/// The text of a Codex stdout `error` event: its `message`, when that is text.
/// The one decoding the usage-limit refusal and the capacity verdict read.
/// §FS-rhei-agents.2.3 §FS-rhei-provider-unavailability.4
fn codex_error_message(event: &serde_json::Value) -> Option<&str> {
    if event["type"] != "error" {
        return None;
    }
    event["message"].as_str()
}

/// Expose Claude stdout result and Codex error.message logical lines.
/// Keep other physical lines and independent signals intact. §FS-rhei-agents.2.3
fn provider_limit_output_lines(
    family: &str,
    captured_lines: &[(rhei_tui::AgentStream, String)],
) -> Vec<String> {
    let mut lines = Vec::new();
    for (stream, raw_line) in captured_lines {
        if *stream == rhei_tui::AgentStream::Stdout {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(raw_line) {
                let text = match family {
                    "claude-code" if value["type"] == "result" => value["result"].as_str(),
                    "codex" => codex_error_message(&value),
                    _ => None,
                };
                if let Some(text) = text {
                    lines.extend(text.lines().map(str::to_owned));
                    continue;
                }
            }
        }
        lines.push(raw_line.clone());
    }
    lines
}
