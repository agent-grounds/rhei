// A descriptor the recorded process closes while the ownership walk inspects it
// is passed over, not inconclusive, in the liveness and the pre-signal probe.
// §FS-rhei-run-headless.3 §FS-rhei-run-headless.7

#[cfg(target_os = "linux")]
mod run_lock_vanished_fd_tests {
    use super::super::*;
    use super::run_descriptor_tests::{descriptor, workspace};
    use std::os::fd::{AsRawFd, OwnedFd};

    /// A file this process holds under an exclusive `flock`, on a descriptor
    /// numbered far above the ones concurrent tests allocate, so the number is
    /// not reused between the close below and the probe's open.
    struct VanishingFd {
        _dir: tempfile::TempDir,
        fd: Option<OwnedFd>,
        number: i32,
    }

    impl VanishingFd {
        fn new() -> Self {
            let dir = tempfile::tempdir().expect("victim dir");
            let file = fs::File::create(dir.path().join("held")).expect("victim file");
            fs2::FileExt::try_lock_exclusive(&file).expect("flock the victim");
            // The duplicate shares the open file description, so it holds the
            // same flock after the original descriptor closes.
            let fd = rustix::io::fcntl_dupfd_cloexec(&file, 700).expect("high descriptor");
            drop(file);
            let number = fd.as_raw_fd();
            Self { _dir: dir, fd: Some(fd), number }
        }

        /// Close the held descriptor when the walk reaches it, as the recorded
        /// process would between the walk's `metadata` and its open. Returns
        /// whether this call closed it.
        fn vanish_if(&mut self, fd: i32) -> bool {
            fd == self.number && self.fd.take().is_some()
        }

        fn vanished(&self) -> bool {
            self.fd.is_none()
        }
    }

    /// The test process holds the current run lock under another run's owner
    /// record, so a complete inspection decides it does not own the lock.
    fn held_by_another_run(running: &RunDescriptor) -> HeldRunLock {
        let mut held = try_acquire_run_lock(&running.workspace).expect("lock").expect("available");
        write_run_lock_owner(&mut held, "other1", running.pid).expect("other run's owner record");
        held
    }

    fn verdict(probe: &ProcessProbe) -> String {
        match probe {
            ProcessProbe::OwnsLock => "OwnsLock".to_string(),
            ProcessProbe::DoesNotOwnLock => "DoesNotOwnLock".to_string(),
            ProcessProbe::Gone => "Gone".to_string(),
            ProcessProbe::Unknown(reason) => format!("Unknown({reason:?})"),
        }
    }

    /// The liveness probe opens the descriptor's `/proc` path and nothing
    /// else. A descriptor closed just before that open fails it with a real
    /// `ENOENT`, and the walk still decides. §FS-rhei-run-headless.3
    #[test]
    #[ignore = "red until #842: a flock'd fd closed before the liveness open makes the verdict Unknown; implement removes this"]
    fn a_descriptor_closed_before_the_liveness_open_is_passed_over() {
        let workspace = workspace();
        let running = descriptor("vanish1", &workspace.path, "2026-12-06T02:00:00Z");
        let _held = held_by_another_run(&running);
        let mut victim = VanishingFd::new();

        let probe = probe_recorded_lock_owner_with(&running, |fd, path| {
            victim.vanish_if(fd);
            // Implement may adapt only this error mapping to the closure's type.
            fs::File::open(path).map_err(|err| err.to_string())
        });

        assert!(victim.vanished(), "the walk never reached the vanishing descriptor");
        assert!(
            matches!(probe, ProcessProbe::DoesNotOwnLock),
            "a descriptor the process no longer has is not one it owns: {}",
            verdict(&probe)
        );
    }

    /// The pre-signal probe falls back to duplicating the descriptor through
    /// the pidfd when the open fails. For a descriptor that is gone the
    /// fallback fails as well, and the open's `ENOENT` still decides.
    /// §FS-rhei-run-headless.7
    #[test]
    #[ignore = "red until #842: a flock'd fd closed before the pre-signal open makes the verdict Unknown; implement removes this"]
    fn a_descriptor_closed_before_the_pre_signal_open_is_passed_over() {
        use rustix::process::{pidfd_getfd, pidfd_open, Pid, PidfdFlags, PidfdGetfdFlags};

        let workspace = workspace();
        let running = descriptor("vanish2", &workspace.path, "2026-12-06T02:00:00Z");
        let _held = held_by_another_run(&running);
        let mut victim = VanishingFd::new();
        let process = pidfd_open(
            Pid::from_raw(running.pid as i32).expect("nonzero pid"),
            PidfdFlags::empty(),
        )
        .expect("pidfd for this process");

        let probe = probe_recorded_lock_owner_with(&running, |fd, path| {
            victim.vanish_if(fd);
            // Implement may adapt only this error mapping to the closure's type.
            match fs::File::open(path) {
                Ok(file) => Ok(file),
                Err(open_err) => pidfd_getfd(&process, fd, PidfdGetfdFlags::empty())
                    .map(fs::File::from)
                    .map_err(|duplicate_err| {
                        format!(
                            "{open_err}; the held descriptor could not be duplicated: \
                             {duplicate_err}"
                        )
                    }),
            }
        });

        assert!(victim.vanished(), "the walk never reached the vanishing descriptor");
        assert!(
            matches!(probe, ProcessProbe::DoesNotOwnLock),
            "a descriptor the process no longer has is not one it owns: {}",
            verdict(&probe)
        );
    }
}
