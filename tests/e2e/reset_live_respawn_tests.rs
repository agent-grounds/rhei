//! A child its supervisor reopens with `rhei reset --task` while the run that
//! already finished it is still live runs again in that run, under an identity
//! of its own, and the run's evidence still verifies (agent-grounds/rhei#837).
//! A ticket reopened after the run halted it on a spent visit runs again too,
//! and its next spending writes its own `spent_visit_halt` record.

// §FS-rhei-reset.2.5.3 §FS-rhei-evidence.2.1 §FS-rhei-evidence.3.3 §FS-rhei-evidence.10.1
// §FS-rhei-verify.3 §FS-rhei-archive.2 §FS-rhei-run-json.2.1

use std::collections::BTreeSet;
use std::fs;

use super::archive_support::{
    archive, elsewhere, index, members, rewrite, rhei_in, verify_archive_json,
};
use super::evidence_support::assert_valid;
use super::reset_live_respawn_support::{
    agent_world, assert_no_collision, program_world, said, LiveReset, SpentReset,
};
use super::spent_visit_halt_support::{digest, halt_lines, payload, records_in, spent_records};
use super::supervision_tests::assert_state_anywhere;
use super::verify_findings_tests::finding;
use super::*;

/// The run finished every task, after the collision check that says why not.
fn assert_finished(world: &LiveReset, run: &CliRun) {
    assert_no_collision(run);
    assert!(run.status.success(), "the run finishes:\n{}", said(run));
    assert_task_state(&world.plan, &world.machine, "1", "completed");
    for child in ["1.1", "1.2"] {
        assert_state_anywhere(&world.plan, &world.machine, child, "completed");
    }
}

/// Every reset the supervisor ran succeeded, and `plan.1.1` was spawned once
/// more than there were resets, each spawn under an identity of its own.
fn assert_respawned(world: &LiveReset, visits: &[u32]) {
    for visit in visits {
        let log = world.reset_log(*visit);
        assert!(log.starts_with("exit=0"), "the visit-{visit} reset succeeds:\n{log}");
        assert!(log.contains("plan.1.1: completed → review"), "it reopens the child:\n{log}");
    }
    let spawns = visits.len() + 1;
    assert_eq!(world.review_spawns(), spawns, "plan.1.1 reviews once per entry");
    let ids = world.review_identities();
    assert_eq!(ids.len(), spawns, "one start record per spawn: {ids:#?}");
    let distinct: BTreeSet<&String> = ids.iter().collect();
    assert_eq!(distinct.len(), spawns, "every spawn has its own invocation_id: {ids:#?}");
}

/// Each start record the store held before a reset holds the same bytes after
/// the run: a reset keeps evidence and no later spawn writes over it.
fn assert_starts_unchanged(world: &LiveReset, visits: &[u32]) {
    for visit in visits {
        let before = world.snapshot_before(*visit);
        assert!(!before.is_empty(), "fixture: the store held start records before reset {visit}");
        for (path, bytes) in before {
            let now =
                fs::read(&path).unwrap_or_else(|err| panic!("{} is gone: {err}", path.display()));
            assert_eq!(now, bytes, "{} changed after reset {visit}", path.display());
        }
    }
}

/// A reset reopens work and refunds nothing: every agent the run spawned,
/// before and after a reset, is charged once against the same bounds.
/// §REQ-bounded-neural-work.1 §REQ-bounded-neural-work.4 §FS-rhei-cost-accounting.3.7
fn assert_every_spawn_charged(world: &LiveReset) {
    let spawned = world.agent_spawns();
    let budget = world.budget();
    assert_eq!(budget["lifetime_invocations"]["consumed"], spawned, "{budget:#}");
}

/// The headline case: the supervisor reopens its finished child on two
/// visits in a row, and the run spawns it twice more and finishes.
/// §FS-rhei-reset.2.5.3 §FS-rhei-evidence.2.1
#[test]
fn a_finished_child_its_supervisor_reopens_runs_again_in_the_same_run() {
    let visits = [2, 3];
    let world = agent_world("reset-live-respawn-agent", &visits);
    let run = world.run();
    assert_finished(&world, &run);
    assert_respawned(&world, &visits);
    assert_starts_unchanged(&world, &visits);
    assert_every_spawn_charged(&world);
}

/// A program child is held to the same identity rule as an agent one.
/// §FS-rhei-evidence.2.1
#[test]
fn a_reopened_program_child_runs_again_under_its_own_identity() {
    let visits = [2];
    let world = program_world("reset-live-respawn-program", &visits);
    let run = world.run();
    assert_finished(&world, &run);
    assert_respawned(&world, &visits);
    assert_starts_unchanged(&world, &visits);
    assert_every_spawn_charged(&world);
}

/// The reopened child's log path is used twice in one run. Verify prunes the
/// first spawn's reference, checks the replacement's bytes, and fails once the
/// replacement is tampered with; the archive packs that path once, with the
/// replacement's bytes, as `rhei.archive.v2`, and the archive an older rhei
/// packed of the run still verifies.
/// §FS-rhei-verify.3 §FS-rhei-archive.2 §FS-rhei-archive.4.2 §FS-rhei-evidence.9.1
#[test]
fn a_log_path_reused_in_one_run_verifies_and_archives_its_replacement() {
    let world = agent_world("reset-live-respawn-verify", &[2]);
    let run = world.run();
    assert_finished(&world, &run);

    let reviews: Vec<serde_json::Value> = world
        .start_records()
        .into_iter()
        .map(|(_, record)| record)
        .filter(|record| record["task_id"] == "plan.1.1" && record["state"] == "review")
        .collect();
    assert_eq!(reviews.len(), 2, "two spawns of the child");
    let log = reviews[0]["log_path"].as_str().expect("log_path").to_string();
    assert_eq!(reviews[1]["log_path"], log.as_str(), "fixture: the reset reuses the log path");
    let replacement = fs::read(world.root.join(&log)).expect("the replacement log");

    let root = world.root.display().to_string();
    let home = world.root.join(".home");
    let verify = || {
        let result = rhei_in(&world.root, &home, &["verify", &root, "--json"]);
        let json: serde_json::Value = serde_json::from_str(&result.stdout).unwrap_or_else(|err| {
            panic!("verify --json: {err}\n{}\n{}", result.stdout, result.stderr)
        });
        (result, json)
    };
    let (result, json) = verify();
    assert!(result.status.success(), "the run verifies: {json:#}");
    assert!(finding(&json, "mismatch").is_none(), "no mismatch: {json:#}");
    assert!(finding(&json, "missing").is_none(), "no missing log: {json:#}");

    let run_id = reviews[0]["run_id"].as_str().expect("run_id").to_string();
    let (_out, out) = elsewhere("reset-live-respawn-archive");
    let tar = out.join("run.tar");
    let packed = archive(&world.root, &run_id, &tar, &[]);
    assert!(packed.status.success(), "rhei archive: {}\n{}", packed.stdout, packed.stderr);
    let copies: Vec<Vec<u8>> = members(&tar)
        .into_iter()
        .filter(|(path, _)| path.ends_with(&log))
        .map(|(_, bytes)| bytes)
        .collect();
    assert_eq!(copies, vec![replacement.clone()], "the archive holds {log} once, the replacement");
    let (unpacked, json) = verify_archive_json(&out, &tar, &[]);
    assert!(unpacked.status.success(), "the archive verifies: {json:#}");
    // It holds a member at a path its reset event removed, so it is the one
    // archive written as v2, which an older reader refuses. §FS-rhei-archive.4.2
    let packed_index = index(&tar);
    assert_eq!(packed_index["schema"], "rhei.archive.v2", "{packed_index:#}");
    assert_valid("rhei.archive.v2", &packed_index);

    // What an older rhei packed of the same run: v1, pruned path-wide, so the
    // replacement is not in it, and read path-wide. §FS-rhei-verify.2.1
    let older = out.join("older.tar");
    let as_v1 = |path: &str, bytes: Vec<u8>| -> Option<Vec<u8>> {
        if path.ends_with(&log) {
            return None;
        }
        if path != "rhei-archive.json" {
            return Some(bytes);
        }
        let mut v1: serde_json::Value = serde_json::from_slice(&bytes).expect("the index");
        v1["schema"] = "rhei.archive.v1".into();
        Some(serde_json::to_vec(&v1).expect("the index serializes"))
    };
    rewrite(&tar, &older, as_v1, &[]);
    let (read, json) = verify_archive_json(&out, &older, &[]);
    assert!(read.status.success(), "an older packer's archive verifies: {json:#}");
    assert!(finding(&json, "missing").is_none(), "nothing is missing: {json:#}");
    let pruned = finding(&json, "pruned").unwrap_or_else(|| panic!("a pruned log: {json:#}"));
    assert_eq!(pruned["path"], log.as_str(), "{json:#}");

    let mut tampered = replacement;
    tampered.extend_from_slice(b"tampered\n");
    fs::write(world.root.join(&log), tampered).expect("tamper with the replacement");
    let (result, json) = verify();
    assert!(!result.status.success(), "a tampered replacement fails: {json:#}");
    let mismatch = finding(&json, "mismatch").unwrap_or_else(|| panic!("a mismatch: {json:#}"));
    assert_eq!(mismatch["path"], log.as_str(), "{json:#}");
}

/// A checkpoint the supervisor takes before it reopens its child names the
/// child's first spawn. The respawn rewrites that spawn record under the same
/// name, task, state, move and attempt, so only its `invocation_id` tells the
/// two processes apart, and a replay after the run refuses the member rather
/// than reading the second process's facts as the first's.
/// §FS-rhei-summary.6.1 §FS-rhei-summary.5
#[test]
fn a_checkpoint_taken_before_a_live_reset_refuses_the_respawns_record() {
    let world = agent_world("reset-live-respawn-checkpoint", &[2]);
    let run = world.run();
    assert_finished(&world, &run);

    let file = world.root.join("witness/checkpoint-2.json");
    let text = fs::read_to_string(&file).expect("the supervisor took a checkpoint");
    let doc: serde_json::Value =
        serde_json::from_str(&text).unwrap_or_else(|err| panic!("checkpoint ({err}):\n{text}"));
    let member = doc["spawns"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|spawn| spawn["task"] == "plan.1.1" && spawn["state"] == "review")
        .unwrap_or_else(|| panic!("the child's first spawn is a member: {doc:#}"))
        .clone();
    let name = member["spawn"].as_str().expect("the spawn file name").to_string();
    let path = world.root.join("runtime/spawns").join(&name);
    let record: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("the respawn's record"))
            .expect("the spawn record parses");
    let tuple = |value: &serde_json::Value| (value["moves"].clone(), value["attempt"].clone());
    assert_eq!(tuple(&record), tuple(&member), "fixture: the respawn rewrote {name}, same tuple");

    let file_arg = file.display().to_string();
    let replay = run_cli("summary", &world.plan, &world.machine, &["--checkpoint", &file_arg]);
    assert!(
        !replay.status.success(),
        "the replay refuses the respawn's record:\n{}",
        said(&replay)
    );
    let named = format!("missing member spawn {name}");
    assert!(replay.stderr.contains(&named), "names {name}:\n{}", said(&replay));

    let identities = world.review_identities();
    let first = member["invocation_id"].as_str().expect("the member carries its record's id");
    assert!(
        identities.iter().any(|id| id == first),
        "{first} is a spawn of the child: {identities:?}"
    );
    assert_ne!(record["invocation_id"], first, "the record now answers for the respawn");
}

/// Author note 5 on #789: `plan.1`'s only attempt spends its visit, `plan.2`
/// reopens it with `rhei reset --task` in the live run, and the run spawns it
/// again, which spends the reopened visit again. Each spending writes its halt
/// line and its own `spent_visit_halt`, though both records name the same
/// ticket, visit, invocation and allowance. A halt line reprinted by a spawn
/// site that declines the visit, as the pool does once more, writes none.
/// §FS-rhei-run-json.2.1 §FS-rhei-reset.2.5.3
fn assert_each_spending_writes_its_record(parallel: bool) {
    let mode = if parallel { "--parallel 2" } else { "sequential" };
    let world = SpentReset::new();
    let run = world.run(parallel);
    assert_no_collision(&run);
    assert_eq!(
        run.status.code(),
        Some(1),
        "{mode}: the spent visit halts the run:\n{}",
        said(&run)
    );
    let log = world.reset_log(&run);
    assert!(log.starts_with("exit=0\nwaited for the halt: True"), "{mode}: the reset:\n{log}");
    assert_eq!(world.spawns_of("plan.1"), 2, "{mode}: plan.1 runs again:\n{}", said(&run));
    assert_eq!(world.spawns_of("plan.2"), 1, "{mode}: plan.2 delivers once");

    let records = records_in(&run.stdout);
    let found = spent_records(&records, "plan.1");
    assert_eq!(found.len(), 2, "{mode}: a record per spending:\n{}", digest(&records));
    assert_eq!(payload(found[0]), payload(found[1]), "{mode}: one key, twice");
    // A halt after a spawn of plan.1 is a spending; any other is a reprint.
    let (mut launched, mut spendings) = (false, 0);
    let halts = halt_lines(&records, "plan.1");
    for (at, record) in records.iter().enumerate() {
        launched |= record["event"] == "slot_assigned" && record["task"] == "plan.1";
        if !halts.iter().any(|halt| std::ptr::eq(*halt, record)) {
            continue;
        }
        let recorded = records.get(at + 1).is_some_and(|next| next["event"] == "spent_visit_halt");
        let seq = &record["seq"];
        assert_eq!(recorded, launched, "{mode}: the halt at seq {seq}:\n{}", digest(&records));
        spendings += usize::from(launched);
        launched = false;
    }
    assert_eq!(spendings, 2, "{mode}: two spendings:\n{}", digest(&records));
}

#[test]
fn a_spent_visit_reopened_in_its_live_run_writes_a_second_spent_visit_halt_record() {
    assert_each_spending_writes_its_record(false);
}

#[test]
fn a_spent_visit_reopened_in_its_live_pool_writes_a_second_spent_visit_halt_record() {
    assert_each_spending_writes_its_record(true);
}
