/// `since` is the journal's time of the move into the gate, and only when the
/// ledger agrees that move is the ticket's latest; anything else is unknown
/// rather than a guess. §FS-rhei-gate-brief.4.4
#[test]
fn gate_since_reads_the_journalled_entry_the_ledger_confirms() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    let runtime = root.join("runtime");
    std::fs::create_dir_all(&runtime).expect("runtime");
    let write = |ledger: &str, journal: &str| {
        std::fs::write(runtime.join("state-transitions.log"), ledger).expect("ledger");
        std::fs::write(runtime.join("transitions.log"), journal).expect("journal");
    };
    let start = "2026-11-22T10:00:00Z  plan.1  start@drafting  runtime/logs/a.log\n";
    let moved = "2026-11-22T10:14:03Z  plan.1  drafting\u{2192}review  runtime/logs/a.log  exit=0\n";
    let other = "2026-11-22T11:00:00Z  plan.2  start@drafting  runtime/logs/b.log\n";

    write("plan.1 todo@drafting\nplan.1 drafting@review\n", &format!("{start}{moved}{other}"));
    assert_eq!(gate_since(root, &runtime, "plan.1", "review").as_deref(), Some("2026-11-22T10:14:03Z"));

    // A release that ended where it started, after the ticket moved itself.
    let ended = "2026-11-22T10:20:00Z  plan.1  end@drafting  runtime/logs/a.log  outcome=completed\n";
    write("plan.1 drafting@review\n", &format!("{start}{ended}"));
    assert_eq!(gate_since(root, &runtime, "plan.1", "review").as_deref(), Some("2026-11-22T10:20:00Z"));

    // The ledger's latest move is elsewhere: the ticket is not where the journal says.
    write("plan.1 drafting@review\nplan.1 review@drafting\n", &format!("{start}{moved}"));
    assert_eq!(gate_since(root, &runtime, "plan.1", "review"), None);

    // Moved by hand after the run: the journal's latest line is not this entry.
    write("plan.1 drafting@parked\nplan.1 parked@review\n", &format!("{start}{moved}"));
    assert_eq!(gate_since(root, &runtime, "plan.1", "review"), None);

    // No journal at all.
    std::fs::remove_file(runtime.join("transitions.log")).expect("remove journal");
    write("plan.1 drafting@review\n", "");
    assert_eq!(gate_since(root, &runtime, "plan.1", "review"), None);
}

/// A gate with no `gate:` block at `human-judgment`, visit `visit`: the brief
/// synthesizes `destination` and `reason`. §FS-rhei-gate-brief.4.1
fn synthesized_gate_view(visit: u64) -> GateView {
    GateView {
        ticket: "agora.1".into(),
        ticket_title: String::new(),
        state: "human-judgment".into(),
        visit,
        since: None,
        plan: PathBuf::new(),
        root: PathBuf::new(),
        brief: rhei_core::gate::Brief::build(rhei_core::gate::BriefParts {
            ticket: "agora.1",
            ticket_title: "Discuss",
            state: "human-judgment",
            visit,
            block: None,
            block_title: None,
            block_summary: None,
            block_display: None,
            request: None,
            destinations: &[],
        }),
        display: None,
        attachments: Vec::new(),
        destinations: Vec::new(),
    }
}

/// The answer path is per ticket and per visit, under the execution root's
/// runtime. §FS-rhei-gate-brief.7.1
#[test]
fn gate_answer_path_names_the_ticket_and_the_visit() {
    let view = synthesized_gate_view(3);
    assert_eq!(view.answer_path(), "runtime/gates/agora.1/human-judgment.3.answer.json");
    let text = render_gate_brief(&view);
    assert!(text.ends_with("rhei gate answer agora.1 --from human-judgment --answers <file|->\n"), "{text}");
}

/// The text shows the answer document the closing command reads, with the
/// version and the whole digest, before that command. §FS-rhei-gate-cmd.2.2
#[test]
fn gate_text_brief_shows_the_answer_document_before_the_command() {
    let view = synthesized_gate_view(1);
    let digest = &view.brief.digest;
    assert!(digest.starts_with("sha256:") && digest.len() == 71, "{digest}");
    let text = render_gate_brief(&view);
    let version = rhei_core::gate::GATE_DOCUMENT_VERSION;
    let expected = [
        "",
        "Answer document (rhei gate schema answer):",
        "  {",
        format!("    \"version\": {version},").as_str(),
        format!("    \"request_digest\": \"{digest}\",").as_str(),
        "    \"answers\": {",
        "      \"destination\": <choice>,",
        "      \"reason\": <text>",
        "    }",
        "  }",
        "",
        "rhei gate answer agora.1 --from human-judgment --answers <file|->",
        "",
    ]
    .join("\n");
    assert!(text.ends_with(&expected), "the text should end with:\n{expected}\ngot:\n{text}");
}

/// A `multi` question's placeholder says its value is an array, and adds
/// `or null` when the question is optional. §FS-rhei-gate-cmd.2.2
#[test]
fn gate_text_brief_says_a_multi_answer_is_an_array() {
    let multi = |id: &str, required: bool| rhei_core::gate::Question {
        id: id.into(),
        kind: rhei_core::gate::QuestionKind::Multi,
        prompt: "Which areas?".into(),
        required,
        options: Some(vec![rhei_core::gate::QuestionOption {
            value: "docs".into(),
            label: None,
            description: None,
        }]),
        help: None,
    };
    let mut view = synthesized_gate_view(1);
    view.brief.questions = vec![multi("areas", true), multi("tags", false)];
    let text = render_gate_brief(&view);
    let expected = [
        "    \"answers\": {",
        "      \"areas\": <multi: array>,",
        "      \"tags\": <multi: array or null>",
        "    }",
    ]
    .join("\n");
    assert!(text.contains(&expected), "the text should hold:\n{expected}\ngot:\n{text}");
}

/// A file a brief shows is reported, never refused: missing, a directory, or a
/// path that leaves the root each say why. §FS-rhei-gate-cmd.2.1
#[test]
fn gate_file_view_says_why_a_file_cannot_be_read() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("here.md"), "x").expect("file");
    std::fs::create_dir_all(dir.path().join("folder")).expect("folder");
    let here = gate_file_view(dir.path(), "here.md");
    assert!(here.readable && here.problem.is_none());
    assert_eq!(gate_file_view(dir.path(), "gone.md").problem.as_deref(), Some("does not exist"));
    assert_eq!(gate_file_view(dir.path(), "folder").problem.as_deref(), Some("is not a file"));
    let escaping = gate_file_view(dir.path(), "../outside.md");
    assert!(!escaping.readable);
    assert!(escaping.problem.as_deref().is_some_and(|problem| problem.contains("..")), "{escaping:?}");
}

/// The latest answer is the one answered last, then the one written last: a
/// copy touched later does not overtake an answer given after it.
/// §FS-rhei-gate-brief.7.3
#[test]
fn the_latest_gate_answer_is_the_last_answered_then_the_last_written() {
    let dir = tempfile::tempdir().expect("tempdir");
    let gates = dir.path().join("runtime/gates/plan.1");
    std::fs::create_dir_all(&gates).expect("gates");
    let answer = |state: &str, at: Option<&str>| {
        let at = at.map(|at| format!(r#", "answered_at": "{at}""#)).unwrap_or_default();
        let text = format!(r#"{{ "version": 1, "request_digest": "sha256:0", "answers": {{}}, "state": "{state}"{at} }}"#);
        std::fs::write(gates.join(format!("{state}.1.answer.json")), text).expect("answer");
    };
    assert!(latest_gate_answer(dir.path(), "plan.1").is_none(), "no answer yet");
    answer("review", Some("2026-11-22T10:00:00Z"));
    answer("vetting", Some("2026-11-22T09:00:00Z"));
    std::fs::write(gates.join("notes.json"), "{}").expect("not an answer");
    let latest = latest_gate_answer(dir.path(), "plan.1").expect("an answer");
    assert_eq!(latest.relative, "runtime/gates/plan.1/review.1.answer.json");

    // A file with no `answered_at` to read ranks below every answer that has one.
    std::fs::write(gates.join("parked.1.answer.json"), "not json").expect("broken");
    let latest = latest_gate_answer(dir.path(), "plan.1").expect("an answer");
    assert_eq!(latest.relative, "runtime/gates/plan.1/review.1.answer.json");
    assert!(latest.document.is_some_and(|found| found.state.as_deref() == Some("review")));
}
