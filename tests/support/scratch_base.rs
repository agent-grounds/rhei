// Where every test directory is made, and the ceiling that keeps rhei inside it.
//
// Shared by the CLI's two harnesses, both as a `#[path] mod` declared at the
// crate root, so `crate::scratch_base` names it from `git_env.rs` and from
// `test_dir.rs` alike. Comments are `//` for the reason `test_dir.rs` gives.
//
// Rhei walks up from wherever a command stands, so where `TMPDIR` points would
// otherwise decide which Panta project a test's omitted target or default
// output resolves to, and which rhei homes its templates come from.
// agent-grounds/rhei#870 is that happening: from a `TMPDIR` under a home
// holding `~/panta`, the suite laid templates into that project. Every test
// directory is made under a base the harness owns, every `rhei` the harness
// starts carries that base as its ceiling, and the base holds a decoy project
// an escaped walk finds before anything above it.

// §REQ-test-isolation.4 §FS-rhei-panta.6.8
#![allow(dead_code)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The variable rhei reads its ceiling from. §FS-rhei-panta.6.8
pub const CEILING_VARIABLE: &str = "RHEI_CEILING_DIRECTORIES";

/// The one directory name the harness owns under `TMPDIR` and under the
/// checkout's `scratchpad/`.
pub const BASE_NAME: &str = "rhei-tests";

/// What the decoy's manifest says, to the person who finds it, and why no
/// loader accepts it: it does not open with a `# Panta:` heading.
const DECOY_MANIFEST: &str = "\
# Not a Panta project

The rhei test harness keeps this directory beside the directories its tests run
in, so that a walk which ignored RHEI_CEILING_DIRECTORIES finds this, and fails
on it, before it finds a real project above TMPDIR (REQ-test-isolation.4,
agent-grounds/rhei#870). Nothing but this file belongs here. Anything else was
written by a test that escaped its own directory: the test that wrote it is the
defect, not this file.
";

/// The base a test directory under `TMPDIR` is made in, with its decoy laid.
pub fn temp_base() -> PathBuf {
    lay(std::env::temp_dir().join(BASE_NAME))
}

/// The base a test directory inside the checkout is made in, for the tests
/// that need a git work tree around them, with its decoy laid.
pub fn scratchpad_base(repo_root: &Path) -> PathBuf {
    lay(repo_root.join("scratchpad").join(BASE_NAME))
}

/// `RHEI_CEILING_DIRECTORIES` for every `rhei` the harness starts: both bases,
/// so one value bounds a test wherever its directory was made.
pub fn ceiling_value() -> OsString {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("a test crate lives two levels under the checkout");
    std::env::join_paths([temp_base(), scratchpad_base(repo_root)])
        .expect("the scratch bases join into one list")
}

/// Create `base` and its decoy project, harmlessly again when it exists or a
/// second process races this one.
pub fn lay(base: PathBuf) -> PathBuf {
    let decoy = base.join("panta");
    std::fs::create_dir_all(&decoy).expect("the harness's scratch base should be created");
    let manifest = decoy.join("index.panta.md");
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&manifest) {
        Ok(mut file) => {
            use std::io::Write;
            file.write_all(DECOY_MANIFEST.as_bytes()).expect("the decoy manifest is written");
        }
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(err) => panic!("the decoy manifest {} cannot be laid: {err}", manifest.display()),
    }
    base
}

/// What stands in the decoy beside its manifest: each entry is something a
/// test that ignored the ceiling wrote there. Empty when nothing escaped.
pub fn escaped_into(base: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(base.join("panta")) else {
        return Vec::new();
    };
    let mut stray: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| entry.file_name() != "index.panta.md")
        .map(|entry| entry.path())
        .collect();
    stray.sort();
    stray
}

/// Fail the test that notices an escape, naming what escaped and how to
/// clear it. Called as a test directory is removed, unless the test is already
/// failing. §REQ-test-isolation.4
pub fn assert_nothing_escaped(test_dir: &Path) {
    let Some(base) = test_dir.parent() else {
        return;
    };
    if base.file_name().is_none_or(|name| name != BASE_NAME) {
        return;
    }
    let stray = escaped_into(base);
    assert!(
        stray.is_empty(),
        "a rhei walk ignored RHEI_CEILING_DIRECTORIES and adopted the harness's decoy \
         project at {}, writing {stray:?} (REQ-test-isolation.4). The test that wrote it \
         started rhei some way that does not set the ceiling: start it through the \
         harness's own helpers. Remove {} to clear this.",
        base.join("panta").display(),
        base.display()
    );
}
