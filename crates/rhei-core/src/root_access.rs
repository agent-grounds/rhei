//! Operation-lifetime exclusion for interrupted operator recovery. §FS-rhei-recover.4

use fs2::FileExt;
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock, Weak};

#[path = "root_access_guidance.rs"]
mod guidance;
pub use guidance::{error_path, refusal_help};
use guidance::{refusal, with_path};

pub const MARKER: &str = ".rhei/forced-recovery.json";

/// The one lever a caller has over where root guards live, named wherever a
/// guard cannot be taken. It is not about root guards alone: an absolute
/// `XDG_STATE_HOME` places the project's budget witness too, so the lever names
/// the witness and asks for one value across every call on the project, since a
/// single redirected call adopts the journal and forks the account. It claims
/// nothing about where the two live while the variable is unset: the guard and
/// witness resolvers fall back differently. §FS-rhei-recover.4.1 §FS-rhei-errors.1.5
const LEVER: &str = "XDG_STATE_HOME places both rhei's root guards and the project's budget \
                     witness; set it to the same writable absolute directory for every rhei \
                     call on this project: redirecting one call alone forks the project's \
                     budget account.";

/// Where a degraded root guard says what it cost. `rhei-core` never writes to
/// the terminal a live run owns, so the CLI substitutes the run's own sink.
/// §FS-rhei-recover.4.1
pub type WarningSink = Box<dyn Fn(&str) + Send + Sync>;

static WARNING_SINK: RwLock<Option<WarningSink>> = RwLock::new(None);

// Canonical roots already warned about. The `HELD` cache cannot carry this: it
// is thread-local and holds `Weak`s, so one root would warn more than once.
// §FS-rhei-recover.4.1
static WARNED: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// Install the sink a degradation warning is written through, or restore the
/// default of one line on stderr. §FS-rhei-recover.4.1
pub fn set_warning_sink(sink: Option<WarningSink>) {
    *WARNING_SINK.write().unwrap_or_else(|poison| poison.into_inner()) = sink;
}

/// One warning per canonical root per process; a lock that is taken is silent.
/// §FS-rhei-recover.4.1
fn warn_once(root: &Path, text: String) {
    {
        let mut warned = WARNED.lock().unwrap_or_else(|poison| poison.into_inner());
        if !warned.insert(root.to_path_buf()) {
            return;
        }
    }
    let sink = WARNING_SINK.read().unwrap_or_else(|poison| poison.into_inner());
    match sink.as_ref() {
        Some(sink) => sink(&text),
        None => eprintln!("{text}"),
    }
}

/// A guard that could not be taken, holding the subjects it measured: the lock
/// it would have created, the execution root it was for, and the error itself.
/// §FS-rhei-errors.1.5
struct GuardFailure {
    kind: io::ErrorKind,
    lock: String,
    root: String,
    cause: String,
}

impl GuardFailure {
    fn new(lock: Option<&Path>, root: &Path, error: &io::Error) -> Self {
        Self {
            kind: error.kind(),
            lock: lock.map_or_else(
                || "in the account state directory".to_owned(),
                |lock| lock.display().to_string(),
            ),
            root: root.display().to_string(),
            cause: error.to_string(),
        }
    }

    /// Exclusive acquisition never degrades, and its refusal names its subject.
    /// The breaks give the lock, the root and the lever a line each to open, so
    /// a rendered diagnostic reads as three subjects rather than one paragraph;
    /// they do not bound how the renderer wraps a line that is still too long.
    /// §FS-rhei-recover.4.1 §FS-rhei-errors.1.5
    fn refusal(&self) -> io::Error {
        // The state-directory remedy belongs to this measured failure. §FS-rhei-errors.6
        refusal(
            self.kind,
            format!(
                "cannot create root guard lock {}\nfor execution root {}: {}\n{LEVER}",
                self.lock, self.root, self.cause
            ),
            LEVER.to_owned(),
        )
    }

    /// A shared acquisition proceeds, and says once what the account cost it.
    /// One line, because a warning is written to stderr rather than rendered.
    /// §FS-rhei-recover.4.1
    fn warning(&self) -> String {
        format!(
            "warning: cannot create root guard lock {} for execution root {}: {}; proceeding \
             without exclusion between rhei processes on that root. {LEVER}",
            self.lock, self.root, self.cause
        )
    }
}

/// Clones retain the same OS lock through derived reads and writes. §FS-rhei-panta.6.6
#[derive(Clone, Debug)]
pub struct RootAccessGuard(Arc<Hold>);

#[derive(Debug)]
struct Hold {
    // `None` is a hold the account could not lock: guarded or unguarded is a
    // property of the hold, never of one nested load. §FS-rhei-recover.4.1
    file: Option<File>,
    exclusive: bool,
}

thread_local! {
    // Re-entrant loads under this thread's exclusive transaction do not relock.
    static HELD: RefCell<BTreeMap<PathBuf, Weak<Hold>>> = const { RefCell::new(BTreeMap::new()) };
}

#[cfg(test)]
thread_local! {
    static CONTENDED: RefCell<Option<std::sync::mpsc::Sender<()>>> = const { RefCell::new(None) };
    // `lock_path` reads the environment on every call and the test binary is one
    // process, so a case that needs its own account state directory overrides the
    // base here rather than racing every other test through `XDG_STATE_HOME`.
    // It is per thread: a case that contends across threads sets it on each of
    // them, or its threads can lock different files and never contend.
    static LOCK_BASE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    // Opens to fail with `Interrupted` before the real attempt runs.
    static INTERRUPTS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

impl Drop for Hold {
    fn drop(&mut self) {
        // An unguarded hold has no OS lock to release. §FS-rhei-recover.4.1
        if let Some(file) = &self.file {
            let _ = FileExt::unlock(file);
        }
    }
}

/// A marker always outranks authored-input lenience. §FS-rhei-recover.4
pub fn check_pending(root: &Path) -> io::Result<()> {
    let mut inaccessible = None;
    for owner in pending_roots(root) {
        if let Err(error) = check_marker(&owner) {
            if error.kind() == io::ErrorKind::Other {
                return Err(error);
            }
            inaccessible.get_or_insert(error);
        }
    }
    inaccessible.map_or(Ok(()), Err)
}

fn check_marker(root: &Path) -> io::Result<()> {
    check_forced_marker(root)?;
    removal::check_removal_marker(root)
}

fn check_forced_marker(root: &Path) -> io::Result<()> {
    let marker = root.join(MARKER);
    // An unsearchable parent cannot establish marker presence or absence. §FS-rhei-run-headless.3
    match fs::symlink_metadata(&marker) {
        Ok(_) => (),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            // The failed object is the marker, not merely its root. §FS-rhei-errors.6
            return Err(with_path(
                &marker,
                io::Error::new(
                    error.kind(),
                    format!("cannot check recovery marker {}: {error}", marker.display()),
                ),
            ));
        }
    }
    // Once existence is established, even unreadable contents mean refusal. §FS-rhei-recover.4
    let bytes = match fs::read(&marker) {
        Ok(bytes) => bytes,
        Err(err) => {
            // Preserve the attended recovery action through I/O adapters. §FS-rhei-errors.6
            return Err(refusal(io::ErrorKind::Other, format!(
            "forced recovery pending: ? ? -> ?; marker {} is unreadable: {err}\nrhei recover {}",
            marker.display(), crate::platform::shell_quote(&root.display().to_string())
        ), "a human operator must inspect the unreadable marker and restore its evidence, then run the recovery command above at an interactive terminal. An agent may not perform the confirmation.".to_owned()));
        }
    };
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    let hop = &value["hop"];
    let field = |key| hop[key].as_str().unwrap_or("?");
    // The refusal carries the recovery command, even through a CLI wrapper. §FS-rhei-errors.6
    Err(refusal(io::ErrorKind::Other, format!(
        "forced recovery pending: {} {} -> {}; marker {}\nrhei recover {}",
        field("task_id"),
        field("from"),
        field("to"),
        marker.display(),
        crate::platform::shell_quote(&root.display().to_string())
    ), "a human operator must finish the pending recovery using the command above at an interactive terminal. An agent may not perform the typed confirmation.".to_owned()))
}

// Unset in every `rhei` binary: only a test binary's in-process code pins it, at
// startup, so no sibling moving `XDG_STATE_HOME` can move a guard. §REQ-test-isolation.6
static PINNED_STATE_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Pin, for the rest of this process, the state directory every root guard and
/// the budget authority resolve under, in place of the account's. This is a hook
/// for test binaries in dependent crates: compiling it in changes nothing until a
/// test calls it, so a built `rhei` still resolves its state directory as
/// §FS-rhei-recover.4 and §FS-rhei-budgets.5.3 say. The first pin wins; a later
/// one returns `false` and moves nothing. §REQ-test-isolation.6
#[doc(hidden)]
pub fn pin_state_dir_for_tests(dir: PathBuf) -> bool {
    crate::budget::pin_authority_base(dir.clone());
    PINNED_STATE_DIR.set(dir).is_ok()
}

/// Lock storage belongs to the account, never to a read-only project. §FS-rhei-recover.4
fn lock_path(root: &Path) -> io::Result<PathBuf> {
    Ok(guard_lock(&guard_state_base()?, root))
}

/// The state directory every root guard resolves under, `rhei/` excluded. A
/// worker that runs a nested `rhei` writes its guards here, so a launch grants
/// it. §FS-rhei-recover.4 §FS-rhei-agents.2.2
pub fn guard_state_base() -> io::Result<PathBuf> {
    #[cfg(test)]
    if let Some(base) = LOCK_BASE.with(|base| base.borrow().clone()) {
        return Ok(base);
    }
    if let Some(base) = PINNED_STATE_DIR.get() {
        return Ok(base.clone());
    }
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            if cfg!(windows) {
                std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
            } else {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state"))
            }
        })
        // No account directory can be inferred: name its supported lever. §FS-rhei-errors.6
        .ok_or_else(|| {
            refusal(
                io::ErrorKind::Other,
                "cannot locate rhei platform state directory".to_owned(),
                LEVER.to_owned(),
            )
        })
}

/// Naming the lock is separate from creating it, so a guard that fails can say
/// which lock it failed on. §FS-rhei-errors.1.5
fn guard_lock(base: &Path, root: &Path) -> PathBuf {
    let key = format!("{:x}", Sha256::digest(root.as_os_str().as_encoded_bytes()));
    base.join("rhei/root-guards").join(format!("{key}.lock"))
}

/// Locate, create and open a root's lock. All three failing are one verdict —
/// the account cannot hold this lock — rather than a list of error codes, which
/// is the distinction this reads the same way on every platform.
/// §FS-rhei-recover.4.1 §REQ-cross-platform
fn open_lock(root: &Path) -> Result<(File, PathBuf), GuardFailure> {
    let path = lock_path(root).map_err(|error| GuardFailure::new(None, root, &error))?;
    let attempt = || {
        #[cfg(test)]
        if INTERRUPTS.with(std::cell::Cell::get) > 0 {
            INTERRUPTS.with(|left| left.set(left.get() - 1));
            return Err(io::Error::from(io::ErrorKind::Interrupted));
        }
        fs::create_dir_all(path.parent().expect("a lock path has a guard directory"))?;
        OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&path)
    };
    // A signal is not a verdict about the filesystem. §FS-rhei-recover.5
    match attempt() {
        Err(error) if error.kind() == io::ErrorKind::Interrupted => attempt(),
        outcome => outcome,
    }
    .map_err(|error| GuardFailure::new(Some(&path), root, &error))
    // Keep the same lock pathname for any later lock-operation error. §FS-rhei-errors.6
    .map(|file| (file, path))
}

impl RootAccessGuard {
    /// Double-check around shared acquisition; callers retain the guard. §FS-rhei-recover.4
    pub fn shared(root: &Path) -> io::Result<Self> {
        Self::acquire(root, false, false).map(|guard| guard.expect("blocking acquisition"))
    }

    /// Only the attended coordinator may inspect a marker under this hold. §FS-rhei-recover.3
    pub fn exclusive(root: &Path) -> io::Result<Self> {
        Self::acquire(root, true, false).map(|guard| guard.expect("blocking acquisition"))
    }

    /// A nonblocking probe allows deterministic contention observation. §FS-rhei-recover.5
    pub fn try_exclusive(root: &Path) -> io::Result<Option<Self>> {
        Self::acquire(root, true, true)
    }

    fn acquire(root: &Path, exclusive: bool, try_only: bool) -> io::Result<Option<Self>> {
        // Retain the actual filesystem subject through diagnostic adapters. §FS-rhei-errors.6
        let root = crate::platform::canonical_path(root).map_err(|err| with_path(root, err))?;
        let held = HELD.with(|held| held.borrow().get(&root).and_then(Weak::upgrade));
        if let Some(held) = held {
            if exclusive && !held.exclusive {
                if try_only {
                    return Ok(None);
                }
                // This is an incompatible in-process lock upgrade. §FS-rhei-errors.1.2
                return Err(refusal(io::ErrorKind::Other,
                    "release shared root access before exclusive recovery".to_owned(),
                    "this is an internal lock-order invariant failure. Report a bug with the command and diagnostic; exclusive recovery must release shared root access first.".to_owned()));
            }
            if !exclusive {
                check_pending(&root)?;
            }
            return Ok(Some(Self(held)));
        }
        if !exclusive {
            check_pending(&root)?;
        }
        let (file, guard_path) = match open_lock(&root) {
            Ok((file, path)) => (Some(file), Some(path)),
            // Publishing or resolving a marker without exclusion is worse than
            // refusing, and a probe reports contention only. §FS-rhei-recover.4.1
            Err(failure) if exclusive || try_only => return Err(failure.refusal()),
            Err(failure) => {
                warn_once(&root, failure.warning());
                (None, None)
            }
        };
        if let Some(file) = &file {
            // Open and lock refer to this same measured pathname. §FS-rhei-errors.6
            let guard_path = guard_path.as_deref().expect("opened guard has a path");
            #[cfg(test)]
            {
                let attempt = if exclusive {
                    file.try_lock_exclusive()
                } else {
                    FileExt::try_lock_shared(file)
                };
                if attempt.is_err() {
                    CONTENDED.with(|sender| {
                        if let Some(sender) = sender.borrow().as_ref() {
                            let _ = sender.send(());
                        }
                    });
                } else {
                    FileExt::unlock(file).map_err(|err| with_path(guard_path, err))?;
                }
            }
            if try_only {
                match file.try_lock_exclusive() {
                    Ok(()) => (),
                    Err(err)
                        if err.kind() == io::ErrorKind::WouldBlock
                            || err.raw_os_error() == fs2::lock_contended_error().raw_os_error() =>
                    {
                        return Ok(None)
                    }
                    Err(err) => return Err(with_path(guard_path, err)),
                }
            } else if exclusive {
                file.lock_exclusive().map_err(|err| with_path(guard_path, err))?;
            } else {
                FileExt::lock_shared(file).map_err(|err| with_path(guard_path, err))?;
            }
        }
        let guard = Self(Arc::new(Hold { file, exclusive }));
        if !exclusive {
            check_pending(&root)?;
        }
        HELD.with(|held| held.borrow_mut().insert(root, Arc::downgrade(&guard.0)));
        Ok(Some(guard))
    }
}

#[cfg(test)]
#[path = "root_access_tests.rs"]
mod tests;

#[path = "root_access_discovery.rs"]
mod discovery;
use discovery::pending_roots;
pub use discovery::{for_file, for_input, input_roots, shared_roots};

#[path = "root_access_removal.rs"]
mod removal;
pub use removal::{own_pending_removal, pending_removal_ticket, OwnedRemoval, REMOVAL_MARKER};
