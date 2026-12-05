//! Charged tails, headroom, ticket metadata and true divergence, using replay
//! validation as a fixture premise before asking for a new diagnosis.
// §FS-rhei-budgets.5.4.4 §FS-rhei-budgets.5.4 §FS-rhei-budgets.10

use super::budget_journal_ahead_support::*;
use serde_json::json;
use std::fs;

#[test]
#[ignore = "red until #798: unwitnessed charges and headroom are inspectable; implement removes this"]
fn journal_ahead_reports_charges_headroom_and_foreign_identity() {
    let world = World::new();
    let receipts = rows(&read(&world.journal));
    let ticket = receipts[3]["payload"]["ticket_identity"].clone();
    let arm = |id: &str| {
        json!({"reservation_id":id,"ticket_identity":ticket,
        "attempt_identity":format!("attempt-{id}"),"window":"2026-12-02",
        "invocation_units":1,"travel_units":0,"spend_reserve_micro":2_000_000,
        "spend_currency":"USD"})
    };
    let mut foreign = receipts[3]["payload"].clone();
    foreign["ticket_identity"] = json!(format!(
        "ticket:{}:22222222-2222-4222-8222-222222222222",
        receipts[0]["project_id"].as_str().unwrap().trim_start_matches("panta:")
    ));
    foreign["display_id"] = json!("elsewhere.9");
    let outside = world.authority.join("other-root/plan.rhei.md");
    foreign["source_path"] = json!(outside);
    world.append(&[
        ("reserve", json!({"reservations":[arm("charged")]})),
        ("start", json!({"reservation_id":"charged","status":"confirmed"})),
        ("spend", json!({"reservation_id":"charged","amount_micro":1_250_000,"currency":"USD","basis":"measured"})),
        ("reserve", json!({"reservations":[arm("released")]})),
        ("release", json!({"reservation_id":"released","proof":"no_start_record"})),
        ("adjust", json!({"old":receipts[0]["payload"]["contract"],"new":{"mode":"lifetime","invocations":50}})),
        ("identity", foreign),
    ]);
    let out = world.show();
    let text = said(&out);
    for phrase in [
        "unwitnessed",
        "work.2",
        "transition",
        "invocation",
        "1.25",
        "USD",
        "adjust",
        "release",
        "elsewhere.9",
    ] {
        assert!(
            text.to_lowercase().contains(&phrase.to_lowercase()),
            "charge/headroom detail {phrase}: {text}"
        );
    }
    assert!(text.contains(&outside.display().to_string()), "foreign source named: {text}");
    assert!(text.contains("50") && text.contains("lifetime"), "adjustment in bound units: {text}");
    let json = world.damaged().to_string();
    for phrase in ["adjust", "release", "elsewhere.9", "1250000"] {
        assert!(json.contains(phrase), "JSON carries charge/headroom fact {phrase}: {json}");
    }
}

#[test]
#[ignore = "red until #798: absent display metadata has identity and null fallbacks; implement removes this"]
fn journal_ahead_metadata_falls_back_to_identity_then_null() {
    let world = World::new();
    let receipts = rows(&read(&world.journal));
    let ticket = receipts[3]["payload"]["ticket_identity"].clone();
    world.append(&[
        (
            "transition",
            json!({"ticket_identity":ticket,
        "transition_receipt_id":"transition:without-display", "from":"check","to":"queued"}),
        ),
        ("future-kind", json!({})),
    ]);
    let report = world.damaged();
    let tail = report["unwitnessed_receipts"].as_array().expect("ordered tail metadata");
    assert_eq!(tail[2], json!({"sequence":6,"kind":"transition","ticket":ticket}));
    assert_eq!(tail[3], json!({"sequence":7,"kind":"future-kind","ticket":null}));
}

#[test]
#[ignore = "red until #798: divergence reports both counts and first unequal sequence; implement removes this"]
fn journal_ahead_true_divergence_keeps_copy_back_with_sequence_context() {
    let world = World::new();
    let original = read(&world.journal);
    let mut receipts = rows(&original);
    receipts[4]["payload"]["display_id"] = json!("historical-name.2");
    // Only the final line changes, so all preceding hashes remain valid.
    let last = original[..original.len() - 1].iter().rposition(|b| *b == b'\n').unwrap() + 1;
    let mut divergent = original[..last].to_vec();
    divergent.extend(serde_json::to_vec(&receipts[4]).unwrap());
    divergent.push(b'\n');
    fs::write(&world.journal, &divergent).unwrap();
    fs::write(&world.witness, &divergent).unwrap();
    world.prove_valid();
    fs::write(&world.witness, &original).unwrap();
    assert!(!original.starts_with(&divergent) && !divergent.starts_with(&original));
    let report = world.damaged();
    assert_eq!(report["damage"], "chain_broken");
    assert_eq!(report["diverges_at"], 5, "first unequal receipt is reported: {report:#}");
    assert_eq!(report["journal_receipts"], 5);
    assert_eq!(report["receipts"], 5);
    assert!(report.get("accept").is_none());
    let text = said(&world.show());
    assert!(text.contains("diverg") && text.contains('5'), "divergence context: {text}");
    assert!(world.shell(report["restore"].as_str().unwrap()).status.success());
    assert_eq!(read(&world.journal), original);
    world.prove_valid();
}
