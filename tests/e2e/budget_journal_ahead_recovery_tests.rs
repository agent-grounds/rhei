//! Exercise complete printed recovery commands in the host shell, including
//! quoted paths, failed backups and subsequent authority retirement.
// §FS-rhei-budgets.5.4.4 §FS-rhei-budgets.10

use super::budget_journal_ahead_support::*;
use std::fs;

fn recover(accept: bool) {
    let world = World::new();
    let journal = read(&world.journal);
    let witness = read(&world.witness);
    let task = read(&world.project.join("work/tasks/2.md"));
    let report = world.damaged();
    let key = if accept { "accept" } else { "restore" };
    let line = report[key].as_str().expect("complete recovery command");
    assert!(said(&world.show()).contains(line), "text offers the same complete command as JSON");
    assert!(line.matches(" && ").count() >= 2, "both originals kept before replacement: {line}");
    let out = world.shell(line);
    assert!(out.status.success(), "offered {key} command: {}", said(&out));
    let kept = world.kept();
    assert_eq!(kept.len(), 2, "both original histories kept beside witness: {kept:?}");
    assert!(kept.iter().all(|p| p.parent() == world.witness.parent()));
    assert!(kept.iter().any(|p| read(p) == journal));
    assert!(kept.iter().any(|p| read(p) == witness));
    let expected = if accept { &journal } else { &witness };
    assert_eq!(read(&world.journal), *expected);
    assert_eq!(read(&world.witness), *expected);
    assert_eq!(rows(expected).len(), if accept { 5 } else { 3 });
    assert_eq!(
        rows(expected).iter().filter(|r| r["kind"] == "transition").count(),
        if accept { 2 } else { 1 },
        "applied travel charges are retained or deliberately discarded"
    );
    assert_eq!(
        read(&world.project.join("work/tasks/2.md")),
        task,
        "discard does not undo task state"
    );
    world.prove_valid();

    // The kept originals cannot be in the project account's remove_dir_all path.
    fs::remove_file(&world.journal).unwrap();
    let out = world.cli(&["budget", "forget", ".", "--reason", "later journal loss"]);
    assert!(out.status.success(), "missing journal can be retired: {}", said(&out));
    let retired: Vec<_> =
        fs::read_dir(world.authority.join("retired")).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(retired.len(), 1);
    for original in kept {
        let kept_after = retired[0].join(original.file_name().unwrap());
        let bytes = read(&kept_after);
        assert!(bytes == journal || bytes == witness, "retirement preserves each original");
    }
}

#[test]
#[ignore = "red until #798: accepting keeps both histories through retirement; implement removes this"]
fn journal_ahead_accept_keeps_receipts_charges_and_retired_originals() {
    recover(true);
}

#[test]
#[ignore = "red until #798: discard backs up both histories before dropping receipts; implement removes this"]
fn journal_ahead_discard_keeps_originals_without_reverting_task_state() {
    recover(false);
}

#[test]
#[ignore = "red until #798: kept-file collisions cannot erase originals; implement removes this"]
fn journal_ahead_recovery_backup_collision_preserves_existing_copies() {
    for key in ["accept", "restore"] {
        let world = World::new();
        let report = world.damaged();
        let line = report[key].as_str().expect("both choices offered");
        let parts: Vec<_> = line.split(" && ").collect();
        assert!(parts.len() >= 3, "backups precede replacement: {line}");
        assert!(world.shell(&parts[..parts.len() - 1].join(" && ")).status.success());
        let kept = world.kept();
        assert_eq!(kept.len(), 2);
        for path in &kept {
            fs::write(path, b"earlier kept history\n").unwrap();
        }
        let before = world.snapshot();
        let out = world.shell(line);
        for path in kept {
            assert_eq!(
                read(&path),
                b"earlier kept history\n",
                "collision must not clobber originals"
            );
        }
        if !out.status.success() {
            assert_eq!(world.snapshot(), before, "refusal leaves live files intact");
        } else {
            assert!(world.kept().len() >= 4, "successful collision uses fresh names");
        }
    }
}

#[test]
#[ignore = "red until #798: a failed backup stops replacement; implement removes this"]
fn journal_ahead_recovery_backup_failure_stops_the_overwrite() {
    for key in ["accept", "restore"] {
        let world = World::new();
        let report = world.damaged();
        let line = report[key].as_str().expect("both choices offered");
        assert!(line.matches(" && ").count() >= 2, "backup steps joined by &&: {line}");
        // Remove the replacement's destination. Its backup must fail, while
        // the final copy, if incorrectly reached, would recreate it.
        let (missing, intact) = if key == "accept" {
            (&world.witness, &world.journal)
        } else {
            (&world.journal, &world.witness)
        };
        let original = read(intact);
        fs::remove_file(missing).unwrap();
        let out = world.shell(line);
        assert!(!out.status.success(), "missing source makes backup fail: {}", said(&out));
        assert!(!missing.exists(), "failed backup must stop final replacement");
        assert_eq!(read(intact), original);
    }
}
