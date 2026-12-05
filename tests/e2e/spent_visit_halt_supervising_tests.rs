//! Issue #789: a spent supervising visit's `spent_visit_halt` carries the
//! unread checkpoint count its halt line names, and its row alone is marked.
// §FS-rhei-run-json.2.1 §FS-rhei-retry.3 §FS-rhei-supervision.3.5 §FS-rhei-list.4.2

use super::spent_visit_halt_support::*;
use super::supervision_retry_support::{cli, exhaust, fixture};
use super::*;
use serde_json::json;

/// The supervisor's second visit fails twice with its subtree held on one
/// unread checkpoint; the rerun's spawn site declines it.
#[test]
#[ignore = "red until #789: a spent supervising visit writes no spent_visit_halt with unread_checkpoints; implement removes this"]
fn a_spent_supervising_visit_records_its_unread_checkpoints() {
    let (dir, plan, _) = fixture();
    exhaust(&dir, &plan);
    let records = event_log(&dir);
    let halts = halt_lines(&records, "plan.1");
    assert_eq!(halts.len(), 1, "one halt line:\n{}", digest(&records));
    let line = halts[0]["text"].as_str().unwrap();
    assert!(line.contains("held with 1 unread checkpoint."), "{line}");
    let found = spent_records(&records, "plan.1");
    assert_eq!(found.len(), 1, "exactly one `{RECORD}`:\n{}", digest(&records));
    let expected = json!({
        "task": "plan.1",
        "state": "supervising",
        "reason_code": "attempts_spent",
        "hold": "unmet",
        "spent": 2,
        "allowance": 2,
        "owed": [],
        "remedy": "rhei retry plan.1",
        "identity": null,
        "unread_checkpoints": 1,
    });
    assert_eq!(payload(found[0]), expected, "the supervising visit's record");

    let listed = cli(&dir, "list", "plan.rhei.md", &["--json"], false);
    assert_success(&listed);
    let listed = rows(&listed.stdout);
    assert_eq!(row(&listed, "plan.1")[MARK], "rhei retry plan.1");
    assert!(row(&listed, "plan.1.2").get(MARK).is_none(), "a held, unspent row is not marked");
}
