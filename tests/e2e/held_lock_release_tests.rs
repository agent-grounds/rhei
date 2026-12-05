//! A lock a test takes through the harness is free the moment the test drops
//! what the helper gave it, even while a sibling test's child sits between fork
//! and exec holding a copy of every descriptor. §REQ-test-isolation.8
//! The locks stand in for a live run and a writer (§FS-rhei-remove.3.3, §FS-rhei-remove.6.1).

use std::fs::File;
use std::io::Read;
use std::os::fd::{AsRawFd, BorrowedFd};
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::thread::JoinHandle;
use std::time::Duration;

use nix::fcntl::{fcntl, FcntlArg, FdFlag};

use super::unique_temp_dir;

/// Start a child the way a sibling test's spawn does, from another thread, and
/// return once it is between fork and exec: it holds a duplicate of every
/// descriptor this process has open, and keeps it for `HOLD` before it execs.
fn a_sibling_child_between_fork_and_exec() -> JoinHandle<()> {
    const HOLD: Duration = Duration::from_millis(500);
    // `pipe` then `FD_CLOEXEC`, since nix has no `pipe2` on macOS; a child forked in between
    // only keeps a copy of each end, and the read below takes one byte without waiting for EOF.
    let (ready, signal) = nix::unistd::pipe().expect("pipe");
    for end in [ready.as_raw_fd(), signal.as_raw_fd()] {
        fcntl(end, FcntlArg::F_SETFD(FdFlag::FD_CLOEXEC)).expect("close the pipe on exec");
    }
    let signal_fd = signal.as_raw_fd();
    let mut child = Command::new("true");
    // SAFETY: write(2) and nanosleep(2) are async-signal-safe; nothing allocates.
    unsafe {
        child.pre_exec(move || {
            let signal = BorrowedFd::borrow_raw(signal_fd);
            nix::unistd::write(signal, b"x").map_err(std::io::Error::from)?;
            std::thread::sleep(HOLD);
            Ok(())
        });
    }
    // `spawn` returns only once the child has exec'd, so it runs on its own thread.
    let sibling = std::thread::spawn(move || {
        let status = child.status().expect("spawn the sibling's child");
        drop(signal);
        assert!(status.success(), "the sibling's child ran: {status}");
    });
    File::from(ready).read_exact(&mut [0u8; 1]).expect("the child reached pre_exec");
    sibling
}

/// The run lock a test holds to stand in for a live run (`hold_run_lock`).
#[test]
fn a_dropped_run_lock_is_free_while_a_sibling_child_is_between_fork_and_exec() {
    let dir = unique_temp_dir("held-run-lock-release");
    let run = super::summary_repricing_support::hold_run_lock(&dir, "held-run");
    let sibling = a_sibling_child_between_fork_and_exec();
    drop(run);
    let retaken = super::summary_repricing_support::hold_run_lock(&dir, "after-release");
    drop(retaken);
    sibling.join().expect("the sibling's thread");
}

/// The plan sidecar a test holds to stand in for another writer (`hold`).
#[test]
fn a_dropped_writer_lock_is_free_while_a_sibling_child_is_between_fork_and_exec() {
    let dir = unique_temp_dir("held-writer-lock-release");
    let sidecar = dir.join("auth.rhei.md.lock");
    let writer = super::remove_resolution_tests::hold(&sidecar);
    let sibling = a_sibling_child_between_fork_and_exec();
    drop(writer);
    let retaken = super::remove_resolution_tests::hold(&sidecar);
    drop(retaken);
    sibling.join().expect("the sibling's thread");
}
