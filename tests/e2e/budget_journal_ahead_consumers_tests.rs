//! Every account-opening consumer must share the diagnosis; attempts to work
//! cannot silently adopt the unwitnessed extension.
// §FS-rhei-budgets.5.4.4 §FS-rhei-budgets.10

use super::budget_journal_ahead_support::*;

#[test]
#[ignore = "red until #798: manual account consumers share the ahead refusal; implement removes this"]
fn journal_ahead_init_adjust_transition_and_removal_share_the_diagnosis() {
    let world = World::new();
    let before = world.snapshot();
    let mut reports = Vec::new();
    for args in [
        vec!["budget", "init", ".", "--invocations", "10", "--reason", "fixture"],
        vec!["budget", "adjust", ".", "--invocations", "10", "--reason", "fixture"],
        vec!["transition", ".", "--task", "work.2", "--from", "check", "--to", "queued"],
        vec!["remove", ".", "--task", "work.2", "--dry-run"],
    ] {
        let out = world.cli(&args);
        let text = said(&out);
        assert_eq!(
            world.snapshot(),
            before,
            "consumer {args:?} writes no history/index/task bytes"
        );
        reports.push((args, text));
    }
    for (args, text) in reports {
        assert!(
            text.contains("ahead") && text.contains("4–5"),
            "consumer {args:?} shares diagnosis: {text}"
        );
    }
}

#[test]
#[ignore = "red until #798: program and agent admission summarize unwitnessed history; implement removes this"]
fn journal_ahead_sequential_and_pool_admission_refuse_before_starting() {
    let mut reports = Vec::new();
    for agent in [false, true] {
        for parallel in ["1", "2"] {
            let world = World::new();
            world.prepare_run(agent);
            let before = world.snapshot();
            let out = world.cli(&["run", ".", "--until-idle", "--no-tui", "--parallel", parallel]);
            let text = said(&out);
            assert!(!out.status.success(), "untrusted account refuses admission: {text}");
            assert_eq!(world.snapshot(), before);
            assert!(!world.project.join("work/spawned").exists(), "no subprocess side effects");
            reports.push((agent, parallel, text));
        }
    }
    for (agent, parallel, text) in reports {
        assert!(
            text.contains("ahead") && text.contains("4–5") && text.contains("work.2"),
            "agent={agent} parallel={parallel} shares concise diagnosis: {text}"
        );
    }
}

#[test]
#[ignore = "red until #798: rhei selection cannot hide account damage; implement removes this"]
fn journal_ahead_show_rhei_selection_narrows_display_only() {
    let world = World::new();
    // A second, uncharged rhei still belongs to the same project account.
    std::fs::write(
        world.project.join("other.rhei.md"),
        "# Rhei: Other\n\n## Tasks\n\n### Task 1: Wait\n**State:** queued\n",
    )
    .unwrap();
    let out = world.cli(&["budget", "show", ".", "--rhei", "other", "--format", "json"]);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    let json: serde_json::Value = serde_json::from_slice(&out.stderr).unwrap();
    assert_eq!(json["error"]["damage"], "journal_ahead");
    assert_eq!(
        json["error"]["unwitnessed_receipts"].as_array().unwrap().len(),
        2,
        "selected rhei does not hide other tickets' unwitnessed history"
    );
}
