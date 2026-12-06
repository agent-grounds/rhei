//! The `spent_visit_halt` record, in both directions: a visit halted on its
//! spent attempts, or a poll visit on its kills, naming `rhei retry`.
//! §FS-rhei-run-json.2.1

use serde_json::{json, Value};

use crate::rhei_tui::event::{RunEvent, SpentVisitRecord};

/// The record's kind on the wire. §FS-rhei-run-json.2.1
const KIND: &str = "spent_visit_halt";

/// Every field the record names, in the order the record table lists them; an
/// optional field is absent rather than `null`. `visit` stays off the wire.
/// §FS-rhei-run-json.2.1
pub(super) fn put_spent_visit_halt(event: &RunEvent, put: &mut dyn FnMut(&str, Value)) {
    let RunEvent::SpentVisitHalt { record } = event else { return };
    put("event", json!(KIND));
    put("task", json!(record.task));
    put("state", json!(record.state));
    put("reason_code", json!(record.reason_code));
    put("hold", json!(record.hold));
    put("spent", json!(record.spent));
    put("allowance", json!(record.allowance));
    put("owed", json!(record.owed));
    put("remedy", json!(record.remedy));
    put("identity", json!(record.identity));
    if let Some(count) = record.unread_checkpoints {
        put("unread_checkpoints", json!(count));
    }
    if let Some(to) = &record.to {
        put("to", json!(to));
    }
    if let Some(inputs) = &record.missing_inputs {
        put("missing_inputs", json!(inputs));
    }
    if let Some(visits) = record.visits {
        put("visits", json!(visits));
    }
}

/// `None` for any other `kind`, so the record dispatch can fall through to it.
/// An unknown `reason_code` or `hold` is carried through as written.
/// §FS-rhei-run-json.2.2
pub(super) fn decode_spent_visit_halt(kind: &str, v: &Value) -> Option<RunEvent> {
    if kind != KIND {
        return None;
    }
    let text = |key: &str| v.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let strings = |key: &str| -> Option<Vec<String>> {
        let items = v.get(key)?.as_array()?;
        Some(items.iter().filter_map(Value::as_str).map(str::to_string).collect())
    };
    let record = SpentVisitRecord {
        task: text("task"),
        state: text("state"),
        reason_code: text("reason_code"),
        hold: text("hold"),
        spent: v.get("spent")?.as_u64()?,
        allowance: v.get("allowance")?.as_u64()?,
        owed: strings("owed")?,
        remedy: text("remedy"),
        identity: v.get("identity").and_then(Value::as_str).map(str::to_string),
        unread_checkpoints: v.get("unread_checkpoints").and_then(Value::as_u64),
        to: v.get("to").and_then(Value::as_str).map(str::to_string),
        missing_inputs: strings("missing_inputs"),
        visits: v.get("visits").and_then(Value::as_u64),
        visit: 0,
    };
    Some(RunEvent::SpentVisitHalt { record })
}
