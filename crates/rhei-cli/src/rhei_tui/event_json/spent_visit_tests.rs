//! The `spent_visit_halt` record survives `rhei attach --json`'s decode and
//! re-encode unchanged, in every shape the record table allows.
//! §FS-rhei-run-json.2.1 §FS-rhei-run-json.2.2

use super::*;
use crate::rhei_tui::event::SpentVisitRecord;
use std::time::{Duration, UNIX_EPOCH};

fn at() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_755_864_202)
}

/// A spent `attempts:` budget with the completion condition unmet.
fn unmet() -> SpentVisitRecord {
    SpentVisitRecord {
        task: "plan.1".to_string(),
        state: "work".to_string(),
        reason_code: "attempts_spent".to_string(),
        hold: "unmet".to_string(),
        spent: 2,
        allowance: 2,
        owed: vec!["delivery (runtime/exports/plan.1/delivery.md)".to_string()],
        remedy: "rhei retry plan.1".to_string(),
        identity: None,
        unread_checkpoints: None,
        to: None,
        missing_inputs: None,
        visits: None,
        visit: 0,
    }
}

/// Encode, decode and encode again; the two lines must be the same record.
fn replayed(record: SpentVisitRecord) -> (Value, SpentVisitRecord) {
    let event = RunEvent::SpentVisitHalt { record };
    let line = encode(Some(7), &event, at(), None).to_string();
    let decoded = decode(&line).unwrap_or_else(|| panic!("decode failed for {line}"));
    assert_eq!(decoded.seq, Some(7));
    let again = encode(decoded.seq, &decoded.event, at(), None).to_string();
    assert_eq!(line, again, "a replay re-emits the record unchanged");
    let RunEvent::SpentVisitHalt { record } = decoded.event else {
        panic!("decoded as another kind: {line}")
    };
    (serde_json::from_str(&line).unwrap(), record)
}

#[test]
fn an_unmet_hold_names_no_edge_and_no_checkpoints() {
    let (wire, decoded) = replayed(unmet());
    assert_eq!(wire["event"], "spent_visit_halt");
    assert!(wire["identity"].is_null(), "identity is present and null, not absent");
    for absent in ["unread_checkpoints", "to", "missing_inputs", "visits", "visit"] {
        assert!(wire.get(absent).is_none(), "{absent} must be absent: {wire}");
    }
    assert_eq!(decoded, unmet());
}

#[test]
fn a_supervising_visit_carries_its_checkpoints_zero_included() {
    for count in [0, 3] {
        let (wire, decoded) = replayed(SpentVisitRecord {
            state: "supervising".to_string(),
            owed: Vec::new(),
            unread_checkpoints: Some(count),
            ..unmet()
        });
        assert_eq!(wire["unread_checkpoints"], count);
        assert_eq!(decoded.unread_checkpoints, Some(count));
    }
}

#[test]
fn a_fanned_out_arm_names_its_identity() {
    let (wire, decoded) =
        replayed(SpentVisitRecord { identity: Some("mock-openai-model-a".into()), ..unmet() });
    assert_eq!(wire["identity"], "mock-openai-model-a");
    assert_eq!(decoded.identity.as_deref(), Some("mock-openai-model-a"));
}

#[test]
fn a_refused_edge_carries_its_destination_and_one_refusal() {
    let refused = SpentVisitRecord {
        hold: "destination_refused".to_string(),
        owed: Vec::new(),
        to: Some("read".to_string()),
        ..unmet()
    };
    let inputs = vec!["note (/w/runtime/plan.1.note.md)".to_string()];
    let (wire, decoded) =
        replayed(SpentVisitRecord { missing_inputs: Some(inputs.clone()), ..refused.clone() });
    assert_eq!(wire["to"], "read");
    assert_eq!(wire["missing_inputs"], json!(inputs));
    assert!(wire.get("visits").is_none());
    assert_eq!(decoded.missing_inputs, Some(inputs));

    let (wire, decoded) = replayed(SpentVisitRecord { visits: Some(2), ..refused });
    assert_eq!(wire["visits"], 2);
    assert!(wire.get("missing_inputs").is_none());
    assert_eq!((decoded.to.as_deref(), decoded.visits), (Some("read"), Some(2)));
}

/// A value a newer rhei adds to either closed set reaches the reader as written.
#[test]
fn an_unknown_reason_code_or_hold_is_carried_through() {
    let (wire, decoded) = replayed(SpentVisitRecord {
        reason_code: "budget_moved".to_string(),
        hold: "lease_lost".to_string(),
        ..unmet()
    });
    assert_eq!(
        (wire["reason_code"].as_str(), wire["hold"].as_str()),
        (Some("budget_moved"), Some("lease_lost"))
    );
    assert_eq!(
        (decoded.reason_code.as_str(), decoded.hold.as_str()),
        ("budget_moved", "lease_lost")
    );
}

#[test]
fn the_record_is_structural_and_numbered() {
    let event = RunEvent::SpentVisitHalt { record: unmet() };
    assert!(is_structural(&event));
}
