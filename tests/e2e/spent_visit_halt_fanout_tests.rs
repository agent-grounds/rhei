//! Issue #789, author's note 2: each spent arm of a fan-out writes its own
//! `spent_visit_halt`, naming the arm by its `identity`, even where the arms
//! share an allowance; the ticket's listing row carries one mark.
// §FS-rhei-run-json.2.1 §FS-rhei-retry.2 §FS-rhei-list.4.2 §FS-rhei-agents.8.1

use super::retry_fanout_tests::fixture;
use super::spent_visit_halt_support::*;
use super::supervision_retry_support::{cli, run, text};
use super::*;
use serde_json::json;

/// Both arms of `work` fail twice, spending `attempts: 2` each. A failed exit
/// prints no halt line, so the third run's spawn site is where both are told.
#[test]
#[ignore = "red until #789: two spent fan-out arms write no spent_visit_halt each; implement removes this"]
fn each_spent_fanout_arm_writes_its_own_record_and_the_row_one_mark() {
    let (dir, _, _) = fixture();
    for _ in 0..2 {
        let out = run(&dir);
        assert!(!out.status.success(), "{}", text(&out));
    }
    let declining = run(&dir);
    assert!(!declining.status.success(), "{}", text(&declining));
    let records = event_log(&dir);
    assert!(
        !records.iter().any(|record| record["event"] == "slot_assigned"),
        "spent arms are not spawned again:\n{}",
        digest(&records)
    );
    let halts = halt_lines(&records, "plan.1");
    assert_eq!(halts.len(), 2, "one halt line per spent arm:\n{}", digest(&records));
    let mut found: Vec<serde_json::Value> =
        spent_records(&records, "plan.1").into_iter().map(payload).collect();
    found.sort_by_key(|record| record["identity"].to_string());
    // Each arm owes its own digest, though each halt line names both.
    let arm = |model: &str| {
        json!({
            "task": "plan.1",
            "state": "work",
            "reason_code": "attempts_spent",
            "hold": "unmet",
            "spent": 2,
            "allowance": 2,
            "owed": [format!("digest (runtime/digest-{model}.md)")],
            "remedy": "rhei retry plan.1",
            "identity": format!("mock-openai-{model}"),
        })
    };
    assert_eq!(found, vec![arm("model-a"), arm("model-b")], "{}", digest(&records));

    let listed = cli(&dir, "list", "plan.rhei.md", &["--json"], false);
    assert_success(&listed);
    let listed = rows(&listed.stdout);
    assert_eq!(row(&listed, "plan.1")[MARK], "rhei retry plan.1", "one mark for the ticket");
}
