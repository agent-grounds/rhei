//! The harness keeps every walk inside the directories its tests are made in,
//! and an escape fails rather than lands. §REQ-test-isolation.4
//!
//! The ceiling the harness sets is rhei's own (§FS-rhei-panta.6.8); these cases
//! prove the harness sets it, and that a spawn which bypassed it would meet the
//! decoy and fail instead of reaching a project above `TMPDIR`
//! (agent-grounds/rhei#870).

use std::fs;
use std::path::Path;

use super::scratch_base;
use super::*;

/// A base of the harness's shape inside the test's own directory, so a case
/// that bypasses the ceiling on purpose meets this decoy and not the shared one.
fn private_base(dir: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let base = scratch_base::lay(dir.join(scratch_base::BASE_NAME));
    let work = base.join("rhei-integ-escaped").join("work");
    fs::create_dir_all(&work).expect("create the escaped test's working directory");
    (base, work)
}

/// Every `rhei` the harness starts carries the ceiling, and it names the base
/// every test directory is made in. §REQ-test-isolation.4 §FS-rhei-panta.6.8
#[test]
fn every_spawn_carries_the_harness_ceiling_above_the_test_directory() {
    let dir = unique_temp_dir("harness-ceiling");
    let cmd = rhei_process();
    let value = cmd
        .get_envs()
        .find(|(key, _)| *key == scratch_base::CEILING_VARIABLE)
        .and_then(|(_, value)| value)
        .expect("the harness sets the ceiling on every spawn");
    let ceilings: Vec<_> = std::env::split_paths(value).collect();
    let base = dir.parent().expect("a test directory has a base");
    assert!(ceilings.iter().any(|ceiling| ceiling == base), "{ceilings:?} lacks {base:?}");
    assert!(base.join("panta/index.panta.md").is_file(), "the base holds its decoy");
}

/// A walk that ignored the ceiling finds the decoy before anything above it and
/// fails on its manifest, writing nothing: the omitted target and the default
/// output alike. §REQ-test-isolation.4 §FS-rhei-panta.6.8
#[test]
fn an_escaped_walk_fails_on_the_decoy_and_writes_nothing() {
    let dir = unique_temp_dir("harness-decoy");
    let (base, work) = private_base(&dir);
    let fix = repo_root().join("crates/rhei-cli/templates/fix");
    let fix = fix.to_str().expect("template path is UTF-8");

    for args in [&["list"][..], &["instantiate", fix][..]] {
        let output = rhei_command(dir.join("home"))
            .env_remove(scratch_base::CEILING_VARIABLE)
            .current_dir(&work)
            .args(args)
            .output()
            .expect("rhei should run");
        let run = CliRun::from(&output);
        assert!(!run.status.success(), "{args:?} adopted the decoy silently:\n{}", run.stdout);
        assert!(
            run.stderr.contains("Malformed heading"),
            "{args:?} names the decoy:\n{}",
            run.stderr
        );
    }
    assert!(scratch_base::escaped_into(&base).is_empty(), "nothing was written into the decoy");
}

/// What a test left in the decoy fails the next test directory removed beside
/// it, naming what was found. §REQ-test-isolation.4
#[test]
fn the_tripwire_names_what_escaped_into_the_decoy() {
    let dir = unique_temp_dir("harness-tripwire");
    let (base, work) = private_base(&dir);
    let test_dir = work.parent().expect("the escaped test's directory").to_path_buf();
    scratch_base::assert_nothing_escaped(&test_dir);

    fs::create_dir_all(base.join("panta/fix")).expect("plant an escaped output");
    let caught = std::panic::catch_unwind(|| scratch_base::assert_nothing_escaped(&test_dir))
        .expect_err("an escaped output fails the test that notices it");
    let message = caught.downcast_ref::<String>().cloned().unwrap_or_else(|| {
        caught.downcast_ref::<&str>().map(|s| s.to_string()).unwrap_or_default()
    });
    assert!(message.contains("RHEI_CEILING_DIRECTORIES"), "{message}");
    assert!(message.contains("fix"), "{message}");
}
