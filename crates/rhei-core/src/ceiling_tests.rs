//! The ceiling's reading of its variable and its bound on a walk, held without
//! touching the process environment. §FS-rhei-panta.6.8

use super::*;

fn listed(dirs: &[&Path]) -> Ceilings {
    let value = std::env::join_paths(dirs).expect("test paths join");
    Ceilings::from_value(Some(&value))
}

/// The walk stops below the ceiling and never yields it or anything above it.
#[test]
fn a_walk_stops_below_the_listed_directory() {
    let temp = tempfile::tempdir().expect("temp dir");
    let ceiling = temp.path().join("ceiling");
    let start = ceiling.join("test/sub");
    std::fs::create_dir_all(&start).expect("create start");

    let ceilings = listed(&[&ceiling]);
    let walked: Vec<&Path> = ceilings.walk_up(&start).collect();
    assert_eq!(walked, vec![start.as_path(), ceiling.join("test").as_path()]);
}

/// A walk that starts at a listed directory examines it and goes on up, as
/// git does: a ceiling bounds the walks that start below it.
#[test]
fn a_walk_starting_at_a_listed_directory_is_not_bounded_by_it() {
    let temp = tempfile::tempdir().expect("temp dir");
    let ceilings = listed(&[temp.path()]);
    let walked: Vec<&Path> = ceilings.walk_up(temp.path()).collect();
    assert_eq!(walked, temp.path().ancestors().collect::<Vec<_>>());
}

/// A listed directory that is not an ancestor bounds nothing, and neither does
/// a relative entry or an empty value.
#[test]
fn entries_that_are_not_ancestors_or_not_absolute_bound_nothing() {
    let temp = tempfile::tempdir().expect("temp dir");
    let start = temp.path().join("a/b");
    std::fs::create_dir_all(&start).expect("create start");
    let elsewhere = tempfile::tempdir().expect("second temp dir");
    let all = start.ancestors().count();

    assert_eq!(listed(&[elsewhere.path()]).walk_up(&start).count(), all);
    assert!(Ceilings::from_value(Some(std::ffi::OsStr::new("relative/dir"))).is_empty());
    assert!(Ceilings::from_value(Some(std::ffi::OsStr::new(""))).is_empty());
    assert!(Ceilings::from_value(None).is_empty());
    assert_eq!(Ceilings::default().walk_up(&start).count(), all);
}

/// A ceiling spelled through a symbolic link holds against a walk that reached
/// the directory by its resolved path, as a working directory is read.
#[cfg(unix)]
#[test]
fn a_ceiling_spelled_through_a_link_stops_the_resolved_walk() {
    let temp = tempfile::tempdir().expect("temp dir");
    let real = std::fs::canonicalize(temp.path()).expect("resolve temp").join("real");
    let start = real.join("test");
    std::fs::create_dir_all(&start).expect("create start");
    let link = temp.path().join("link");
    std::os::unix::fs::symlink(&real, &link).expect("link the ceiling");

    let ceilings = listed(&[&link]);
    let walked: Vec<&Path> = ceilings.walk_up(&start).collect();
    assert_eq!(walked, vec![start.as_path()]);
}

/// git receives the listed directories after whatever its own variable holds,
/// and nothing at all when none are listed.
#[test]
fn git_receives_the_listed_directories() {
    let temp = tempfile::tempdir().expect("temp dir");
    let value = listed(&[temp.path()]).git_value().expect("a value for git");
    let entries: Vec<PathBuf> = std::env::split_paths(&value).collect();
    assert!(entries.iter().any(|entry| entry == temp.path()), "{entries:?}");
    assert!(Ceilings::default().git_value().is_none());
}
