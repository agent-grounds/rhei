//! #798's five-versus-three regression, with controls for the fixture premises.
// §FS-rhei-budgets.5.4.4 §FS-rhei-budgets.10

use super::budget_journal_ahead_support::*;
use serde_json::json;
use std::fs;

#[test]
#[ignore = "red until #798: show names the valid unwitnessed tail; implement removes this"]
fn journal_ahead_show_reports_both_histories_and_the_ordered_tail() {
    let world = World::new();
    let before = world.snapshot();
    let report = world.damaged();
    assert_eq!(before, world.snapshot(), "JSON inspection writes no account, index or task bytes");
    assert_eq!(
        report["damage"], "journal_ahead",
        "a replay-valid extension is not chain_broken: {report:#}"
    );
    assert_eq!(report["health"], "damaged");
    assert_eq!(report["receipts"], 3, "existing member still counts witness receipts");
    assert_eq!(report["journal_receipts"], 5);
    assert_eq!(
        report["unwitnessed_receipts"],
        json!([
        {"sequence":4,"kind":"identity","ticket":"work.2"},
        {"sequence":5,"kind":"transition","ticket":"work.2"}])
    );
    assert!(report["accept"].is_string() && report["restore"].is_string());
    assert!(report.get("forget").is_none() && report.get("trim").is_none());
    let out = world.show();
    assert!(!out.status.success());
    let text = said(&out);
    for phrase in [
        "journal_ahead",
        "5 receipts",
        "3 receipts",
        "#4 identity",
        "#5 transition",
        "work.2",
        "discard",
        "4–5",
        "task state",
        "writers",
        "accept",
    ] {
        assert!(text.to_lowercase().contains(phrase), "show includes {phrase}: {text}");
    }
    assert!(!text.contains("its tail is what was lost"), "false loss claim removed: {text}");
    assert_eq!(before, world.snapshot(), "text inspection is read-only");
}

#[test]
#[ignore = "red until #798: work and forget refuse with safe context; implement removes this"]
fn journal_ahead_run_and_forget_refuse_without_changing_history_or_tasks() {
    let world = World::new();
    world.prepare_run(false);
    let before = world.snapshot();
    let out = world.cli(&["run", ".", "--until-idle", "--no-tui"]);
    assert!(!out.status.success());
    assert_eq!(before, world.snapshot(), "refused work writes no history, index or task bytes");
    let run_text = said(&out);
    let out = world.cli(&["budget", "forget", ".", "--reason", "choose later"]);
    assert!(!out.status.success());
    assert_eq!(before, world.snapshot(), "refused forget cannot reset or retire this account");
    let text = said(&out);
    assert!(
        text.contains("accept") && text.contains("discard"),
        "forget offers both choices: {text}"
    );
    assert!(!world.authority.join("retired").exists());
    for phrase in ["ahead", "4–5", "identity", "transition", "work.2", "discard", "budget show"] {
        assert!(run_text.contains(phrase), "run refusal includes {phrase}: {run_text}");
    }
}

#[test]
#[ignore = "red until #798: long-tail refusal summarizes instead of enumerating; implement removes this"]
fn journal_ahead_long_tail_keeps_the_run_refusal_concise() {
    let world = World::new();
    fs::copy(&world.journal, &world.witness).unwrap();
    for _ in 0..20 {
        world.edge("work.2", "check", "queued");
        world.edge("work.2", "queued", "check");
    }
    world.prove_valid();
    fs::write(&world.witness, &world.old_witness).unwrap();
    world.prepare_run(false);
    let out = world.cli(&["run", ".", "--until-idle", "--no-tui"]);
    let text = said(&out);
    assert!(!out.status.success());
    assert!(text.contains("4–45"), "range replaces the per-receipt list: {text}");
    assert!(
        text.contains("41")
            && text.contains("transition")
            && text.contains("identity")
            && text.contains("work.2")
            && text.contains("budget show"),
        "kind counts and ticket: {text}"
    );
    assert!(
        !text.contains("#44") && text.len() < 5000,
        "refusal does not grow per receipt: {text}"
    );
    assert_eq!(world.damaged()["unwitnessed_receipts"].as_array().unwrap().len(), 42);
    let show = said(&world.show());
    assert!(
        show.contains("#44 transition") && show.contains("#45 transition"),
        "show keeps full list: {show}"
    );
}

#[test]
#[ignore = "red until #798: trim exposes a journal ahead of the whole witness; implement removes this"]
fn journal_ahead_torn_prefix_offers_only_trim_then_both_choices() {
    let world = World::new();
    let mut torn = world.old_witness.clone();
    torn.extend_from_slice(b"{\"schema\":");
    fs::write(&world.witness, &torn).unwrap();
    let report = world.damaged();
    assert_eq!(report["damage"], "witness_torn");
    assert!(report.get("accept").is_none() && report.get("restore").is_none());
    let trim = report["trim"].as_str().unwrap();
    assert!(world.shell(trim).status.success());
    assert_eq!(read(&world.witness), world.old_witness);
    assert!(world.kept().iter().any(|p| read(p) == torn));
    assert_eq!(
        world.damaged()["damage"],
        "journal_ahead",
        "trim must reclassify the remaining prefix"
    );
}

/// Control: #536's original shape is already correct before #798.
#[test]
fn journal_ahead_control_equal_plus_fragment_trims_to_verified() {
    let world = World::new();
    let whole = read(&world.journal);
    let mut torn = whole.clone();
    torn.extend_from_slice(b"{\"schema\":");
    fs::write(&world.witness, torn).unwrap();
    let report = world.damaged();
    assert_eq!(report["damage"], "witness_torn");
    assert!(report.get("accept").is_none() && report.get("restore").is_none());
    assert!(world.shell(report["trim"].as_str().unwrap()).status.success());
    assert_eq!(read(&world.witness), whole);
    world.prove_valid();
}
