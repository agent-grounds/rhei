//! What every scenario of issue #789 reads back: the run's records, the
//! `spent_visit_halt` among them, and the rows of `rhei list --json`.
// §FS-rhei-run-json.2.1 §FS-rhei-list.4.2

use super::*;
use serde_json::Value;

/// The record kind a halt naming `rhei retry` writes. §FS-rhei-run-json.2.1
pub(super) const RECORD: &str = "spent_visit_halt";

/// The listing field that marks the same visit between runs. §FS-rhei-list.4.2
pub(super) const MARK: &str = "spent_visit";

/// Every record of a `--json` stream or of `runtime/events.jsonl`, in order.
pub(super) fn records_in(jsonl: &str) -> Vec<Value> {
    jsonl
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            serde_json::from_str(line).unwrap_or_else(|err| panic!("not a record ({err}): {line}"))
        })
        .collect()
}

/// The durable form of the last run's stream. §FS-rhei-run-json.3
pub(super) fn event_log(root: &Path) -> Vec<Value> {
    records_in(&fs::read_to_string(root.join("runtime/events.jsonl")).unwrap_or_default())
}

/// The `spent_visit_halt` records of `task`, in stream order.
pub(super) fn spent_records<'a>(records: &'a [Value], task: &str) -> Vec<&'a Value> {
    records.iter().filter(|record| record["event"] == RECORD && record["task"] == task).collect()
}

/// The halt lines the run printed for `task`: messages, at `warn` or, for a
/// kill halt, `error`, that open with the prefix scripts match.
/// §FS-rhei-agents.3.2.1
pub(super) fn halt_lines<'a>(records: &'a [Value], task: &str) -> Vec<&'a Value> {
    let prefix = format!("halting Task {task} in state");
    records
        .iter()
        .filter(|record| record["event"] == "message")
        .filter(|record| {
            record["text"].as_str().is_some_and(|t| t.trim_start().starts_with(&prefix))
        })
        .collect()
}

/// A record without its envelope, which is what a scenario pins exactly.
/// §FS-rhei-run-json.2
pub(super) fn payload(record: &Value) -> Value {
    let mut payload = record.clone();
    if let Some(object) = payload.as_object_mut() {
        for key in ["seq", "ts", "event"] {
            object.remove(key);
        }
    }
    payload
}

/// The run as a reader skims it: every record but the budget snapshots, one
/// per line, so a failure shows what the stream said instead.
pub(super) fn digest(records: &[Value]) -> String {
    records
        .iter()
        .filter(|record| record["event"] != "budget_snapshot")
        .map(|record| match record["event"].as_str() {
            Some("message") => format!("message: {}", record["text"].as_str().unwrap_or_default()),
            _ => record.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The rows of a `rhei list --json` listing.
pub(super) fn rows(stdout: &str) -> Vec<Value> {
    match serde_json::from_str(stdout) {
        Ok(Value::Array(rows)) => rows,
        other => panic!("`rhei list --json` must print an array, got {other:?}:\n{stdout}"),
    }
}

/// The one row of `id`.
pub(super) fn row<'a>(rows: &'a [Value], id: &str) -> &'a Value {
    let found: Vec<&Value> = rows.iter().filter(|row| row["id"] == id).collect();
    assert_eq!(found.len(), 1, "exactly one row of {id}: {rows:?}");
    found[0]
}

/// `baseline` as a halted row must read it: the same object and one key more.
pub(super) fn marked(baseline: &Value, remedy: &str) -> Value {
    let mut row = baseline.clone();
    row.as_object_mut().expect("a listing row is an object").insert(MARK.into(), remedy.into());
    row
}

/// Whether any row of a listing carries the mark.
pub(super) fn any_marked(rows: &[Value]) -> bool {
    rows.iter().any(|row| row.get(MARK).is_some())
}
