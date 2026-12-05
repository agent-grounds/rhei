//! Issue #789, author's note 1: a spent visit whose last attempt met its
//! completion condition while the destination refused the edge carries the
//! hold as data. `hold` is `destination_refused`, `to` names the destination,
//! and the refusal is the destination's spent `visits:` budget or its missing
//! inputs. `owed` stays the work's own debt, and `remedy` stays the retry.
// §FS-rhei-run-json.2.1 §FS-rhei-errors.1.5.2 §FS-rhei-errors.1.5.1 §FS-rhei-list.4.2

use super::spent_visit_halt_support::*;
use serde_json::{json, Value};

/// The record of `task`, after its halt line names the refused edge, without
/// the envelope. §FS-rhei-run-json.2.1
fn refused_record(records: &[Value], task: &str, edge: &[&str], run: &str) -> Value {
    let halts = halt_lines(records, task);
    assert_eq!(halts.len(), 1, "{run}: one halt line for {task}:\n{}", digest(records));
    let line = halts[0]["text"].as_str().unwrap();
    for named in edge {
        assert!(line.contains(named), "{run}: the halt line must name {named:?}: {line}");
    }
    let found = spent_records(records, task);
    assert_eq!(found.len(), 1, "{run}: one `{RECORD}` for {task}:\n{}", digest(records));
    assert!(
        found[0]["seq"].as_u64() > halts[0]["seq"].as_u64(),
        "{run}: the record follows its halt line"
    );
    payload(found[0])
}

/// The issue #764 loop: `check-review` allows two visits, so the third audit
/// finishes and its edge back is refused. The program re-spawns until its two
/// attempts are spent; a later run's spawn site declines it.
#[test]
#[ignore = "red until #789: a destination-refused spent visit writes no spent_visit_halt with its refused edge; implement removes this"]
fn spent_visit_behind_spent_destination_visits_records_the_refused_edge() {
    use super::spent_destination_support::{text, Worker, World, REFUSAL};
    for parallel in [1, 2] {
        let world = World::new(Worker::Program, parallel, false);
        world.change_machine("    initial: true", "    initial: true\n    attempts: 2");
        for _ in 0..2 {
            let out = world.run();
            assert_eq!(out.status.code(), Some(1), "--parallel {parallel}: {}", text(&out));
        }
        let declining = world.run();
        world.assert_spent(&declining, true);
        let records = event_log(&world.dir);
        let listed = rows(&world.cli(&["list", ".", "--json"]).stdout);
        for id in ["index.1", "index.2"] {
            let run = format!("--parallel {parallel} declining run");
            let edge = ["2 attempts spent on this visit", "'check-review'", REFUSAL];
            let record = refused_record(&records, id, &edge, &run);
            let expected = json!({
                "task": id,
                "state": "audit",
                "reason_code": "attempts_spent",
                "hold": "destination_refused",
                "to": "check-review",
                "visits": 2,
                "spent": 2,
                "allowance": 2,
                "owed": [],
                "remedy": format!("rhei retry {id}"),
                "identity": null,
            });
            assert_eq!(record, expected, "{run}: the refused edge is data");
            assert_eq!(
                row(&listed, id)[MARK],
                format!("rhei retry {id}"),
                "the mark stays the retry"
            );
        }
    }
}

/// The issue #770 fixture: `draft` declares no outputs, so its agent is spawned
/// again on each successful visit while `read`'s required input is missing. The
/// second run spends the visit, the third declines it at its spawn site.
#[test]
#[ignore = "red until #789: a destination-refused spent visit writes no spent_visit_halt with its missing input; implement removes this"]
fn spent_visit_behind_a_missing_destination_input_records_the_input_not_owed() {
    use super::refused_input_support::{text, Outputs, Worker, World};
    let world = World::new(Worker::Agent, Outputs::Bare);
    let entries: Vec<String> =
        world.note_paths().iter().map(|path| format!("note ({path})")).collect();
    let unspent = world.run();
    world.assert_refused(&unspent);
    // The attempt that spends the visit prints only the no-advance warning, no
    // halt line, so it writes no record: the record follows the line.
    let spending = world.run();
    world.assert_refused(&spending);
    assert_eq!(world.calls("draft"), 2, "both attempts ran, each exited 0: {}", text(&spending));
    let records = event_log(&world.dir);
    assert!(halt_lines(&records, "plan.1").is_empty(), "spending run:\n{}", digest(&records));
    assert!(spent_records(&records, "plan.1").is_empty(), "spending run:\n{}", digest(&records));

    let declining = world.run();
    world.assert_refused(&declining);
    assert_eq!(world.calls("draft"), 2, "a spent visit is not spawned again");
    let run = "declining run";
    let records = event_log(&world.dir);
    let edge = ["2 attempts spent on this visit", "edge into 'read' is refused"];
    let mut record = refused_record(&records, "plan.1", &edge, run);
    let inputs = record.as_object_mut().unwrap().remove("missing_inputs");
    let inputs: Vec<String> = serde_json::from_value(inputs.unwrap_or_default())
        .unwrap_or_else(|_| panic!("{run}: `missing_inputs` is an array of strings"));
    assert!(
        inputs.len() == 1 && entries.contains(&inputs[0]),
        "{run}: `missing_inputs` names the input as one of {entries:?}: {inputs:?}"
    );
    let expected = json!({
        "task": "plan.1",
        "state": "draft",
        "reason_code": "attempts_spent",
        "hold": "destination_refused",
        "to": "read",
        "spent": 2,
        "allowance": 2,
        "owed": [],
        "remedy": "rhei retry plan.1",
        "identity": null,
    });
    assert_eq!(record, expected, "{run}: the input is the refusal's, never `owed`");
    let listed = rows(&world.cli(&["list", "plan.rhei.md", "--json"]).stdout);
    assert_eq!(row(&listed, "plan.1")[MARK], "rhei retry plan.1", "the mark stays the retry");
}
