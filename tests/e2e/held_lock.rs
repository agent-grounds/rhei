//! The one way a test holds an OS lock: a guard that unlocks before it closes.
//! The locks stand in for a live run and a writer (§FS-rhei-remove.3.3, §FS-rhei-remove.6.1).

use std::fs;
use std::io::{self, Read};
use std::ops::{Deref, DerefMut};

/// An exclusive `flock`-family lock a test holds to stand in for another
/// process, released by unlocking and then closing, so it is free the moment
/// the guard drops even while a sibling's child holds an inherited copy of the
/// descriptor between fork and exec. §REQ-test-isolation.8
pub struct HeldLock(fs::File);

impl HeldLock {
    /// Take `file`'s lock without waiting, panicking with `what` if it is held.
    pub fn try_exclusive(file: fs::File, what: &str) -> Self {
        fs2::FileExt::try_lock_exclusive(&file).expect(what);
        Self(file)
    }

    /// Wait for `file`'s lock, panicking with `what` if taking it fails.
    pub fn exclusive(file: fs::File, what: &str) -> Self {
        fs2::FileExt::lock_exclusive(&file).expect(what);
        Self(file)
    }

    /// Hold `file` unlocked: a stale record in the shape of a held one, whose
    /// drop is a no-op unlock and a close.
    pub fn unlocked(file: fs::File) -> Self {
        Self(file)
    }
}

impl Drop for HeldLock {
    fn drop(&mut self) {
        // Unlock first: closing releases nothing while another process holds a copy.
        let _ = fs2::FileExt::unlock(&self.0);
    }
}

impl Deref for HeldLock {
    type Target = fs::File;

    fn deref(&self) -> &fs::File {
        &self.0
    }
}

impl DerefMut for HeldLock {
    fn deref_mut(&mut self) -> &mut fs::File {
        &mut self.0
    }
}

/// Lets `serde_json::from_reader(&lock)` read the owner record the way it read a `&File`.
impl Read for &HeldLock {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        (&self.0).read(buf)
    }
}
