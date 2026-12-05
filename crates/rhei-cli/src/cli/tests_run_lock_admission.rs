// A root admitted mid-run takes its run lock under the startup policy. The
// witness is the run's own stop: a contended root's wait ends at its first poll,
// so nothing here sleeps, signals, or waits out a holder.

// §FS-rhei-run.2.6 §FS-rhei-run.3.2 §REQ-cross-platform.3

mod run_lock_admission_tests {
    use super::super::*;
    use std::sync::mpsc;

    /// The one call into admission acquisition, so the consolidation redirects
    /// these tests by editing this line alone.
    fn acquire_admitted(root: &Path) -> MietteResult<Vec<HeldRunLock>> {
        acquire_run_locks_for_roots([root.to_path_buf()].iter(), &default_run_options())
    }

    /// Admit a root whose run lock this test holds, on a thread of its own run
    /// that is already stopping. With `boundary`, the `run-lock-contended` test
    /// hook ends the acquisition with an error naming it. Returns the root and
    /// the outcome: how many locks were taken, or the error's text.
    fn admit_contended_root(boundary: bool) -> (String, Result<usize, String>) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let _held = try_acquire_run_lock(&root).unwrap().expect("the test holds the run lock");
        let (tx, rx) = mpsc::channel();
        let worker_root = root.clone();
        std::thread::spawn(move || {
            let owner = NEXT_RUN_ID.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            set_run_owner(owner);
            mark_run_stopping(owner);
            if boundary {
                FORCED_BOUNDARY.with(|hook| {
                    *hook.borrow_mut() = Some(Box::new(|point| {
                        if point == "run-lock-contended" {
                            Err(miette!("reached the run-lock-contended boundary"))
                        } else {
                            Ok(())
                        }
                    }))
                });
            }
            let outcome = acquire_admitted(&worker_root);
            FORCED_BOUNDARY.with(|hook| hook.borrow_mut().take());
            let _ = tx.send(outcome.map(|locks| locks.len()).map_err(|err| err.to_string()));
        });
        let outcome = rx
            .recv_timeout(Duration::from_secs(10))
            .expect("a stopping run's wait for a held root ends at its first poll");
        (root.display().to_string(), outcome)
    }

    /// A foreground run that finds an admitted root's lock held queues for it
    /// the way startup does — interruptibly — rather than taking it or refusing
    /// with the detached child's conflict. §FS-rhei-run.2.6 §FS-rhei-run.3.2
    #[test]
    fn a_foreground_admission_waits_interruptibly_for_a_contended_root() {
        let (root, outcome) = admit_contended_root(false);
        let error = outcome.expect_err("a root this test holds cannot be taken");
        assert!(error.contains(&format!("stopped waiting for the run lock on {root}")), "{error}");
        assert!(!error.contains("a run is already live"), "a foreground run queues: {error}");
    }

    /// Admission runs startup's acquisition rather than a copy of it: the
    /// test-only boundary startup reaches on a contended lock, just before it
    /// announces the wait, is reached on admission too. §FS-rhei-run.2.6 §FS-rhei-recover.5
    #[test]
    #[ignore = "red until #807: admission acquisition does not run the shared startup policy; implement removes this"]
    fn admission_reaches_the_contended_boundary_startup_reaches() {
        let (_, outcome) = admit_contended_root(true);
        let error = outcome.expect_err("the boundary ends the acquisition");
        assert!(
            error.contains("reached the run-lock-contended boundary"),
            "admission acquired outside the shared startup policy: {error}"
        );
    }
}
