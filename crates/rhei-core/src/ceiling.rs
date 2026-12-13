//! The directories no upward walk of rhei's looks in, nor above them.
//! §FS-rhei-panta.6.8
//!
//! Every walk rhei makes up a directory's ancestors goes through [`walk_up`],
//! and every `git` it starts through [`bound_git`], so the bound is one rule
//! read in one place rather than a check each walk remembers.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The variable that lists the ceiling directories. §FS-rhei-panta.6.8
pub const CEILING_VARIABLE: &str = "RHEI_CEILING_DIRECTORIES";

/// git's name for the same bound, which every `git` rhei starts receives.
/// §FS-rhei-panta.6.8
pub const GIT_CEILING_VARIABLE: &str = "GIT_CEILING_DIRECTORIES";

/// The listed directories, each kept as spelled and as resolved, so a walk
/// that reaches one by either path stops there. §FS-rhei-panta.6.8
#[derive(Clone, Debug, Default)]
pub struct Ceilings {
    dirs: Vec<(PathBuf, Option<PathBuf>)>,
}

impl Ceilings {
    /// What [`CEILING_VARIABLE`] lists now.
    pub fn from_env() -> Self {
        Self::from_value(std::env::var_os(CEILING_VARIABLE).as_deref())
    }

    /// Read a value spelled as the variable is: absolute entries, separated
    /// the way the platform separates `PATH`; any other entry is ignored.
    /// §FS-rhei-panta.6.8
    pub fn from_value(value: Option<&std::ffi::OsStr>) -> Self {
        let dirs = value
            .map(|value| {
                std::env::split_paths(value)
                    .filter(|dir| dir.is_absolute())
                    .map(|dir| {
                        let resolved = std::fs::canonicalize(&dir).ok();
                        (dir, resolved)
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ceilings { dirs }
    }

    /// Whether nothing is listed, so no walk is bounded.
    pub fn is_empty(&self) -> bool {
        self.dirs.is_empty()
    }

    /// Whether `level` is a listed directory, by its spelling or by its
    /// resolved path. §FS-rhei-panta.6.8
    pub fn stops_at(&self, level: &Path) -> bool {
        if self.dirs.is_empty() {
            return false;
        }
        if self.dirs.iter().any(|(spelled, _)| spelled == level) {
            return true;
        }
        let Ok(real) = std::fs::canonicalize(level) else {
            return false;
        };
        self.dirs
            .iter()
            .any(|(spelled, resolved)| *spelled == real || resolved.as_ref() == Some(&real))
    }

    /// `start`, then each of its ancestors up to, and not including, the first
    /// listed one. `start` itself is always yielded, listed or not: as in git, a
    /// ceiling bounds the walks that start below it. §FS-rhei-panta.6.8
    pub fn walk_up<'a>(&'a self, start: &'a Path) -> impl Iterator<Item = &'a Path> + 'a {
        bounded(start, move |level| self.stops_at(level))
    }

    /// The `GIT_CEILING_DIRECTORIES` a `git` rhei starts receives: what the
    /// variable already holds, then these directories, spelled and resolved.
    /// `None` when nothing is listed, so the variable is left as it was.
    /// §FS-rhei-panta.6.8
    pub fn git_value(&self) -> Option<OsString> {
        if self.dirs.is_empty() {
            return None;
        }
        let inherited = std::env::var_os(GIT_CEILING_VARIABLE);
        let mut entries: Vec<PathBuf> = inherited
            .as_deref()
            .map(|value| std::env::split_paths(value).collect())
            .unwrap_or_default();
        for (spelled, _) in &self.dirs {
            entries.push(spelled.clone());
            if let Ok(plain) = crate::platform::canonical_path(spelled) {
                if plain != *spelled {
                    entries.push(plain);
                }
            }
        }
        std::env::join_paths(entries).ok()
    }
}

/// `start` and every ancestor an upward walk from it may examine, under the
/// ceiling [`CEILING_VARIABLE`] lists now. §FS-rhei-panta.6.8
pub fn walk_up(start: &Path) -> impl Iterator<Item = &Path> {
    let ceilings = Ceilings::from_env();
    bounded(start, move |level| ceilings.stops_at(level))
}

/// `start`, always, then each ancestor until `stops` names one.
fn bounded<'a>(
    start: &'a Path,
    stops: impl Fn(&Path) -> bool + 'a,
) -> impl Iterator<Item = &'a Path> + 'a {
    start
        .ancestors()
        .enumerate()
        .take_while(move |(index, level)| *index == 0 || !stops(level))
        .map(|(_, level)| level)
}

/// Bound the repository a `git` rhei starts may find by the same ceiling.
/// §FS-rhei-panta.6.8
pub fn bound_git(command: &mut Command) -> &mut Command {
    if let Some(value) = Ceilings::from_env().git_value() {
        command.env(GIT_CEILING_VARIABLE, value);
    }
    command
}

#[cfg(test)]
#[path = "ceiling_tests.rs"]
mod tests;
