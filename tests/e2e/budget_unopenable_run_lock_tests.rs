//! A run whose lock file cannot be opened for writing is still live while
//! something holds that lock.
//!
//! Before an admission releases another run's unstarted reservation, and before
//! any surface calls a started reserve `unsettled`, budget recovery asks whether
//! the owning run is gone. Only acquiring its execution-root lock proves that
//! (§FS-rhei-budgets.6.2), and no reader of a run lock takes one it could not
//! open as free (§FS-rhei-run-headless.3). A read-only lock file is how that
//! open fails on every platform: mode 0444 on Unix, the read-only attribute on
//! Windows. Either way the lock is held, so the live run keeps both reservations.

// §FS-rhei-budgets.6.2 §FS-rhei-run-headless.3 §REQ-bounded-neural-work.4

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::budget_edge_support::account_journal;
use super::budget_support::*;
use super::*;

/// One instant for the seeded receipts, the read and the admission, so all of
/// them fall on the same budget day. §FS-rhei-budgets.3.3.1
const NOW: &str = "2026-12-05T12:00:00Z";

/// A held run lock reads as live whatever the file's permissions say.
///
/// The test holds the owner's lock through a read-only handle, as a live run
/// would hold it, and then makes the file read-only. `rhei budget show` must
/// count the owner's started reserve as in flight rather than `unsettled`, and
/// the next admission on the account must leave its unstarted reservation
/// outstanding rather than release it with `proof: "no_start_record"`. The same
/// scenario with a writable lock file is the control: it shows the fixture
/// stages a live owner, so a failure here is the read-only file and nothing else.
// §FS-rhei-budgets.6.2 §FS-rhei-run-headless.3
#[test]
#[ignore = "red until #799: a held run lock that cannot be opened read+write reads as gone and its reservation is released; implement removes this"]
fn a_held_run_lock_whose_file_is_read_only_keeps_the_runs_reservations() {
    let control = live_owner_scenario("budget-writable-run-lock", false)
        .expect("a writable lock file is never skipped");
    assert_eq!(
        control,
        Verdict { unsettled: 0, released: 0 },
        "fixture broken: a held, writable run lock was already read as gone"
    );

    let Some(subject) = live_owner_scenario("budget-read-only-run-lock", true) else {
        return;
    };
    assert_eq!(
        subject,
        Verdict { unsettled: 0, released: 0 },
        "a held run lock whose file cannot be opened read+write was read as gone: \
         `unsettled` counts the live run's started reserve and `released` its \
         unstarted reservation (§FS-rhei-budgets.6.2)"
    );
}

/// What budget recovery made of the live owner.
#[derive(Debug, PartialEq, Eq)]
struct Verdict {
    /// `spend.unsettled` in `rhei budget show --format json`.
    unsettled: u64,
    /// `release` receipts the admission wrote for the owner's unstarted reservation.
    released: usize,
}

/// Stage a live owner whose lock file is read-only or not, and ask recovery
/// about it twice: once through `rhei budget show` and once through a real
/// admission from another execution root on the same account.
///
/// `None` where a read-only file still opens read+write, which is Unix root.
fn live_owner_scenario(prefix: &str, read_only: bool) -> Option<Verdict> {
    let (dir, plan, machine) = setup_with_agent(prefix, FINISHING_MACHINE, FINISHING_AGENT, "");
    let owner = dir.join("owner");
    let lock_path = owner.join(".rhei/run.lock");
    fs::create_dir_all(lock_path.parent().expect("lock has a parent")).expect("create owner .rhei");
    fs::write(&lock_path, "").expect("create the owner's run lock");
    let reader = fs::File::open(&lock_path).expect("open the owner's run lock for reading");
    let _held = HeldLock::try_exclusive(reader, "hold the owner's run lock");
    let _read_only = read_only.then(|| ReadOnly::set(&lock_path));
    if read_only && fs::OpenOptions::new().read(true).write(true).open(&lock_path).is_ok() {
        if !cfg!(unix) {
            panic!(
                "{} still opens read+write with the read-only attribute set, so this \
                 test cannot stage the refusal",
                lock_path.display()
            );
        }
        eprintln!(
            "skipped: {} still opens read+write at mode 0444 (running as root?)",
            lock_path.display()
        );
        return None;
    }

    seed_reservation(&dir, &owner, "started", "owner-attempt-1");
    let unstarted = seed_reservation(&dir, &owner, "unstarted", "owner-attempt-2");

    let shown = show_json(&plan);
    let unsettled = shown["spend"]["unsettled"]
        .as_u64()
        .unwrap_or_else(|| panic!("show reports spend.unsettled; got {shown}"));
    assert_success(&run_plan(&plan, &machine, Some(NOW)));
    let released = account_journal(&dir)
        .iter()
        .filter(|receipt| {
            receipt["kind"] == "release" && receipt["payload"]["reservation_id"] == unstarted
        })
        .count();
    Some(Verdict { unsettled, released })
}

/// Append one reservation `owner` holds to the project's account, the way a run
/// does, and return its id. `stage` is `started` or `unstarted`.
fn seed_reservation(root: &Path, owner: &Path, stage: &str, attempt: &str) -> String {
    let home = home_for(root);
    fs::create_dir_all(home.join("state")).expect("create the state directory");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_budget-reservation-fixture"));
    cmd.env("HOME", &home).env("XDG_STATE_HOME", home.join("state")).env("RHEI_BUDGET_NOW", NOW);
    cmd.arg(root).arg(owner).arg(stage).arg(attempt);
    let seeded = CliRun::from(&cmd.output().expect("run the budget reservation fixture"));
    assert_success(&seeded);
    seeded.stdout.trim().to_owned()
}

/// `rhei budget show <PLAN> --format json`, parsed.
fn show_json(plan: &Path) -> serde_json::Value {
    let root = plan.parent().expect("plan has a parent");
    let mut cmd: Command = rhei_command(home_for(root));
    cmd.args(["budget", "show"]).arg(plan).args(["--format", "json"]);
    cmd.env("RHEI_BUDGET_NOW", NOW);
    let shown = CliRun::from(&cmd.output().expect("rhei budget show runs"));
    assert_success(&shown);
    serde_json::from_str(&shown.stdout)
        .unwrap_or_else(|err| panic!("show prints JSON ({err}):\n{}", shown.stdout))
}

/// A file made read-only for as long as the guard lives, and given its own
/// permissions back when it drops, so the fixture directory can be removed on
/// Windows as well. §REQ-cross-platform.3
struct ReadOnly {
    path: PathBuf,
    permissions: fs::Permissions,
}

impl ReadOnly {
    fn set(path: &Path) -> Self {
        let permissions = fs::metadata(path).expect("lock metadata").permissions();
        let mut read_only = permissions.clone();
        read_only.set_readonly(true);
        fs::set_permissions(path, read_only).expect("make the lock file read-only");
        Self { path: path.to_path_buf(), permissions }
    }
}

impl Drop for ReadOnly {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.path, self.permissions.clone());
    }
}
