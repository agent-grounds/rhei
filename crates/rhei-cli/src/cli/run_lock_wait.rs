// The one foreground run-lock acquisition policy: the roots a run locks at
// startup and the roots it admits mid-run are taken here, by the same code.

/// Take the run lock of every root, in the order given — callers pass the
/// canonical sorted order, so every run acquires in one global order.
///
/// A **detached child** must not wait: its launcher is holding a handshake
/// open, and a blocked child turns a lock refusal into a 30-second "did not
/// report itself ready" for a run that never had a chance. It fails fast with
/// the same diagnostic the launcher's own pre-check gives — which is what
/// catches the case a per-workspace launch lock cannot: two launches on
/// different member plans that share a root. The caller says whether it is
/// one, because a test cannot set the inherited variable that decides it.
///
/// A **foreground** run keeps blocking, because waiting on a contended lock is
/// a queueing idiom people use on purpose. It says whose run it is waiting for
/// first: silent blocking is indistinguishable from a hang.
///
/// Startup and live admission both call this, so a newly admitted root is
/// refused or waited on exactly as a startup root is. What else the caller
/// holds while it waits is the caller's to decide.
// §FS-rhei-run.2.6 §FS-rhei-run-headless.1.1
fn acquire_run_locks<'a>(
    roots: impl IntoIterator<Item = &'a PathBuf>,
    detached: bool,
    opts: &RunOptions,
) -> MietteResult<Vec<HeldRunLock>> {
    let mut locks = Vec::new();
    for root in roots {
        match try_acquire_run_lock(root)? {
            Some(lock) => locks.push(lock),
            None if detached => return Err(run_lock_conflict(root)),
            None => {
                // §FS-rhei-recover.5: observe a real contended run lock in isolated tests.
                #[cfg(test)]
                forced_boundary("run-lock-contended")?;
                announce_run_lock_wait(root, opts.json());
                locks.push(wait_for_run_lock(root)?);
            }
        }
    }
    Ok(locks)
}

/// How often a queued run re-tries the lock it is waiting for.
const RUN_LOCK_WAIT_POLL: Duration = Duration::from_millis(200);

/// Wait for a contended run lock the way the rest of the run waits: in slices
/// the interrupt handler can end.
///
/// A blocking `flock` is not one of them. The handler sets a flag and returns,
/// so a process parked inside `flock` goes straight back into the syscall and
/// the operator's Ctrl+C does nothing at all — which is what turned the wait
/// this run now announces into a wait it could not cancel. The queueing
/// behaviour is unchanged: it still blocks until the lock frees.
// §FS-rhei-run.2.6 §FS-rhei-run.3.2
fn wait_for_run_lock(root: &Path) -> MietteResult<HeldRunLock> {
    loop {
        if let Some(lock) = try_acquire_run_lock(root)? {
            return Ok(lock);
        }
        if interrupt_requested() {
            return Err(miette!(
                help = "the run that holds it is untouched; `rhei runs` shows what is live",
                "stopped waiting for the run lock on {}",
                root.display()
            ));
        }
        interruptible_sleep(RUN_LOCK_WAIT_POLL);
    }
}

/// One line naming the holder before a foreground run blocks on its lock.
// §FS-rhei-run.2.6 §FS-rhei-run-json.1
fn announce_run_lock_wait(root: &Path, json: bool) {
    let holder = read_descriptor(&run_descriptor_path(root))
        .filter(|run| !run.liveness().has_ended())
        .map(|run| format!("run {} (pid {})", run.id, run.pid))
        .unwrap_or_else(|| "another run".to_string());
    let line = format!("Waiting for {holder} to release the run lock on {}...", root.display());
    if json || stdout_carries_json_records() {
        eprintln!("{line}");
    } else {
        println!("{line}");
    }
}
