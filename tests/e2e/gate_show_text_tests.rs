//! Black-box contract for answering a gate from the text of `rhei gate show`
//! alone: before its closing command, the text shows the answer document that
//! command reads, with `version` and the whole digest, so an answer built from
//! the text and nothing else is accepted. §FS-rhei-gate-cmd.2.2
//! §FS-rhei-gate-brief.6

use serde_json::{json, Map, Value};

use super::gate_support::*;
use super::*;

const HEADER: &str = "Answer document (rhei gate schema answer):";

/// `rhei gate show <ticket>` as a person reads it.
fn show_text(fx: &GateFixture, ticket: &str) -> String {
    let result = fx.rhei(&["gate", "show", ticket]);
    assert_success(&result);
    result.stdout
}

/// What the text gives `field`: the value on its line `"<field>": <value>,`,
/// read as JSON, or `None` when the text has no such line.
fn field_in_text(text: &str, field: &str) -> Option<Value> {
    let key = format!("\"{field}\":");
    text.lines().find_map(|line| {
        let value = line.trim().strip_prefix(&key)?.trim().trim_end_matches(',');
        serde_json::from_str(value).ok()
    })
}

/// The answer a caller writes with only the text to go on: each field the text
/// gives, and the caller's answers. A field the text does not give is left out,
/// because the caller has no other source for it.
fn answer_from_text(text: &str, answers: Value) -> String {
    let mut document = Map::new();
    for field in ["version", "request_digest"] {
        if let Some(value) = field_in_text(text, field) {
            document.insert(field.to_string(), value);
        }
    }
    document.insert("answers".to_string(), answers);
    Value::Object(document).to_string()
}

/// The answer document the text shows, as it stands: the lines after the
/// header, up to the blank line before the closing command.
fn document_in_text(text: &str) -> String {
    let Some((_, after)) = text.split_once(&format!("{HEADER}\n")) else {
        panic!("the text shows no answer document under {HEADER:?}:\n{text}");
    };
    let block: Vec<&str> = after.lines().take_while(|line| !line.is_empty()).collect();
    block.join("\n")
}

/// `rhei gate answer <ticket> --from <gate> --answers <file> --dry-run`, with
/// `document` written to the file.
fn dry_run(fx: &GateFixture, ticket: &str, gate: &str, document: &str) -> CliRun {
    let file = fx.root().join(format!("text-answer-{ticket}.json"));
    fs::write(&file, document).expect("answer file");
    let file = file.display().to_string();
    fx.rhei(&["gate", "answer", ticket, "--from", gate, "--answers", &file, "--dry-run"])
}

/// What every text brief holds, whatever its source: `version`, the digest
/// `--json` prints, whole, a pointer to the answer's schema, and the closing
/// command still on the last line.
fn assert_text_shows_the_answer_document(fx: &GateFixture, ticket: &str, gate: &str, text: &str) {
    let digest = fx.gate_json(&["show", ticket])["digest"].clone();
    assert_eq!(field_in_text(text, "version"), Some(json!(1)), "the text names `version`:\n{text}");
    assert_eq!(
        field_in_text(text, "request_digest"),
        Some(digest),
        "the text's `request_digest` is `--json`'s `digest`, whole:\n{text}"
    );
    assert!(text.contains("rhei gate schema answer"), "the text names the schema:\n{text}");
    let closing = format!("\nrhei gate answer {ticket} --from {gate} --answers <file|->\n");
    assert!(text.ends_with(&closing), "the closing command is the last line:\n{text}");
}

/// The ticket's case: a caller who reads only the text, writes the answer it
/// leads to and runs the dry run is accepted, not refused for a missing
/// `version` and `request_digest`. §FS-rhei-gate-cmd.2.2
#[test]
fn an_answer_built_from_the_text_brief_alone_is_accepted() {
    let fx = gate_fixture("gate-text-answer");
    fx.prepare_review("verdict.1", GOOD_REQUEST);
    fx.enter("verdict.1", "review");

    let text = show_text(&fx, "verdict.1");
    let answer = answer_from_text(&text, json!({ "approve": true }));
    let run = dry_run(&fx, "verdict.1", "review", &answer);
    assert_success(&run);
    assert_text_shows_the_answer_document(&fx, "verdict.1", "review", &text);

    // The document as §FS-rhei-gate-cmd.2.2 draws it: an optional question's
    // placeholder says that `null` will do.
    let digest =
        fx.gate_json(&["show", "verdict.1"])["digest"].as_str().expect("digest").to_string();
    let tail = [
        "",
        HEADER,
        "  {",
        "    \"version\": 1,",
        format!("    \"request_digest\": \"{digest}\",").as_str(),
        "    \"answers\": {",
        "      \"approve\": <boolean>,",
        "      \"note\": <text or null>",
        "    }",
        "  }",
        "",
        "rhei gate answer verdict.1 --from review --answers <file|->",
        "",
    ]
    .join("\n");
    assert!(text.ends_with(&tail), "the text should end with:\n{tail}\ngot:\n{text}");
}

/// A placeholder is never taken for a value: the document copied as it stands
/// is refused, and the same document with each placeholder replaced by a
/// value is accepted. §FS-rhei-gate-cmd.2.2
#[test]
fn the_answer_document_in_the_text_is_refused_unfilled_and_accepted_filled() {
    let fx = gate_fixture("gate-text-skeleton");
    fx.enter("verdict.2", "vetting");

    let text = show_text(&fx, "verdict.2");
    let document = document_in_text(&text);
    let unfilled = dry_run(&fx, "verdict.2", "vetting", &document);
    assert_eq!(unfilled.status.code(), Some(1), "an unfilled document is refused:\n{document}");
    assert_stderr_contains(&unfilled, "invalid: the answer is not JSON");

    let filled = document.replace("<boolean>", "true").replace("<text or null>", "null");
    assert_success(&dry_run(&fx, "verdict.2", "vetting", &filled));
}

/// A gate with no block and a brief whose request went missing ask the
/// synthesized `destination` and `reason`, and static questions ask their
/// own; each text shows the document, and each answer built from it is
/// accepted. §FS-rhei-gate-cmd.2.2 §FS-rhei-gate-brief.4.1 §FS-rhei-gate-brief.4.2
#[test]
fn every_kind_of_brief_shows_the_answer_document_in_its_text() {
    let fx = gate_fixture("gate-text-sources");
    fx.prepare_review("verdict.1", GOOD_REQUEST);
    fx.enter("verdict.1", "review");
    fs::remove_file(fx.root().join("runtime/gates/verdict.1.request.json"))
        .expect("remove the request");
    fx.enter("verdict.2", "vetting");
    fx.enter("verdict.3", "parked");

    let cases = [
        ("verdict.1", "review", json!({ "destination": "drafting", "reason": "Request gone" })),
        ("verdict.2", "vetting", json!({ "approve": true })),
        ("verdict.3", "parked", json!({ "destination": "drafting", "reason": "Redraft" })),
    ];
    for (ticket, gate, answers) in cases {
        let text = show_text(&fx, ticket);
        let run = dry_run(&fx, ticket, gate, &answer_from_text(&text, answers));
        assert_success(&run);
        assert_text_shows_the_answer_document(&fx, ticket, gate, &text);
    }
    let degraded = show_text(&fx, "verdict.1");
    for line in ["      \"destination\": <choice>,\n", "      \"reason\": <text>\n"] {
        assert!(degraded.contains(line), "missing {line:?}:\n{degraded}");
    }
    // The problems come first, then the document, then the closing command.
    let problems =
        degraded.find("\nThe brief degraded").expect("the degraded text lists its problems");
    let document = degraded.find(HEADER).expect("the degraded text shows the answer document");
    let closing = degraded.rfind("\nrhei gate answer verdict.1 ").expect("the closing command");
    assert!(problems < document && document < closing, "out of order:\n{degraded}");
}

/// A request asking a required and an optional `multi` question, beside the
/// `approve` that `review`'s routes read.
const MULTI_REQUEST: &str = r#"{
  "version": 1,
  "title": "Rule on the areas",
  "questions": [
    { "id": "approve", "kind": "boolean", "prompt": "Ship it?" },
    { "id": "areas", "kind": "multi", "prompt": "Which areas?",
      "options": [{ "value": "docs" }, { "value": "code" }] },
    { "id": "tags", "kind": "multi", "prompt": "Any tags?", "required": false,
      "options": [{ "value": "urgent" }] }
  ]
}"#;

/// A `multi` placeholder says its value is an array, so the document filled
/// with arrays of option values is accepted, and copied unfilled is refused.
/// §FS-rhei-gate-cmd.2.2 §FS-rhei-gate-brief.6.1
#[test]
fn a_multi_placeholder_says_its_value_is_an_array() {
    let fx = gate_fixture("gate-text-multi");
    fx.prepare_review("verdict.1", MULTI_REQUEST);
    fx.enter("verdict.1", "review");

    let text = show_text(&fx, "verdict.1");
    let document = document_in_text(&text);
    for line in ["\"areas\": <multi: array>,", "\"tags\": <multi: array or null>"] {
        assert!(document.contains(line), "missing {line:?}:\n{document}");
    }
    let unfilled = dry_run(&fx, "verdict.1", "review", &document);
    assert_eq!(unfilled.status.code(), Some(1), "an unfilled document is refused:\n{document}");
    assert_stderr_contains(&unfilled, "invalid: the answer is not JSON");

    let filled = document
        .replace("<boolean>", "true")
        .replace("<multi: array>", r#"["docs", "code"]"#)
        .replace("<multi: array or null>", r#"["urgent"]"#);
    assert_success(&dry_run(&fx, "verdict.1", "review", &filled));
}
