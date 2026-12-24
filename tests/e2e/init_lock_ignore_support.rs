//! A scratch git repository for the ignore rules `rhei init` seeds, isolated
//! from every ignore source but the ones init writes. §FS-rhei-init.3.1
//!
//! Git reads ignore rules from more places than the repository's own
//! `.gitignore`: the global `core.excludesFile`, whose default is
//! `$XDG_CONFIG_HOME/git/ignore`, and the system config. A developer whose
//! global excludes hide `*.lock` would see these tests pass for the wrong
//! reason, so every `git` and every `rhei` here runs with an empty global
//! config, no system config, and `HOME` and `XDG_CONFIG_HOME` inside the
//! scratch directory.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use super::{git_command, rhei_command, unique_temp_dir, CliRun, TestDir};

/// The three generated-output entries init has always seeded. §FS-rhei-init.3
pub const GENERATED_OUTPUT: [&str; 3] =
    ["runtime/", ".rhei/cache/", ".agent-grounds/rhei/budgets/"];

/// The four lock rules init seeds after them. §FS-rhei-init.3.1
pub const LOCK_RULES: [&str; 4] =
    ["*.md.lock", "runtime.*.lock", "**/.rhei/*.lock", "**/.rhei/spawn-locks/"];

/// Lock files rhei keeps in an execution root, relative to that root: the plan
/// and journal sidecars, and what it keeps in `.rhei/`. §FS-rhei-init.3.1
pub const ROOT_LOCKS: [&str; 7] = [
    "index.panta.md.lock",
    "web.rhei.md.lock",
    "runtime.state-transitions.log.lock",
    "runtime.notes.md.lock",
    ".rhei/run.lock",
    ".rhei/headless-launch.lock",
    ".rhei/spawn-locks/task-web.1-review.json.lock",
];

/// The same for a workspace rhei `ops/`, its own execution root nested in the
/// project. §FS-rhei-init.3.1
pub const NESTED_LOCKS: [&str; 7] = [
    "ops/index.rhei.md.lock",
    "ops/tasks/01-deploy.md.lock",
    "ops/runtime.state-transitions.log.lock",
    "ops/runtime.notes.md.lock",
    "ops/.rhei/run.lock",
    "ops/.rhei/headless-launch.lock",
    "ops/.rhei/spawn-locks/task-ops.1-review.json.lock",
];

/// What a repository versions beside those locks, which no seeded rule may
/// hide: authored scripts in `.rhei/`, dependency lockfiles, and the plans.
/// §FS-rhei-init.3.1
pub const AUTHORED: [&str; 9] = [
    ".rhei/gh-ci-status.py",
    "ops/.rhei/commit-and-push.py",
    "Cargo.lock",
    "package-lock.json",
    "ops/Cargo.lock",
    "index.panta.md",
    "web.rhei.md",
    "ops/index.rhei.md",
    "ops/tasks/01-deploy.md",
];

/// A git repository at `<dir>/repo` with one empty commit, and the isolated
/// home every command in it runs under.
pub struct Scratch {
    _dir: TestDir,
    pub home: PathBuf,
    pub repo: PathBuf,
    config: PathBuf,
    global_config: PathBuf,
}

impl Scratch {
    pub fn new(prefix: &str) -> Self {
        let dir = unique_temp_dir(prefix);
        let home = dir.join("home");
        let config = dir.join("config");
        let repo = dir.join("repo");
        for path in [&home, &config, &repo] {
            fs::create_dir_all(path).expect("the scratch directories are created");
        }
        let global_config = dir.join("empty.gitconfig");
        fs::write(&global_config, "").expect("the empty global git config is written");
        let scratch = Scratch { _dir: dir, home, repo, config, global_config };
        scratch.git(&["init", "-q", "."]);
        scratch.git(&["commit", "-q", "--allow-empty", "-m", "empty"]);
        scratch
    }

    /// The isolation every command here carries, set after the harness's own
    /// scrub of `GIT_*` so it is kept.
    fn isolate(&self, cmd: &mut Command) {
        cmd.env("GIT_CONFIG_GLOBAL", &self.global_config)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", &self.config)
            .env("GIT_AUTHOR_NAME", "rhei e2e")
            .env("GIT_AUTHOR_EMAIL", "e2e@example.invalid")
            .env("GIT_COMMITTER_NAME", "rhei e2e")
            .env("GIT_COMMITTER_EMAIL", "e2e@example.invalid");
    }

    /// `git <args…>` in the repository, which must succeed.
    pub fn git(&self, args: &[&str]) -> Output {
        let out = self.git_raw(args);
        assert!(
            out.status.success(),
            "`git {}` failed in {}:\n{}",
            args.join(" "),
            self.repo.display(),
            String::from_utf8_lossy(&out.stderr)
        );
        out
    }

    fn git_raw(&self, args: &[&str]) -> Output {
        let mut cmd = git_command();
        self.isolate(&mut cmd);
        cmd.current_dir(&self.repo).args(args).output().expect("git should start")
    }

    /// `rhei <args…>` from `cwd`, which must succeed.
    pub fn rhei(&self, cwd: &Path, args: &[&str]) -> CliRun {
        let mut cmd = rhei_command(&self.home);
        self.isolate(&mut cmd);
        let run = CliRun::from(&cmd.current_dir(cwd).args(args).output().expect("rhei should run"));
        assert!(
            run.status.success(),
            "`rhei {}` failed in {}:\nstdout:\n{}\nstderr:\n{}",
            args.join(" "),
            cwd.display(),
            run.stdout,
            run.stderr
        );
        run
    }

    /// Stage and commit everything, then require a clean tree: the state a
    /// user is in right after committing what init wrote.
    pub fn commit_all(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
        let left = self.untracked();
        assert!(left.is_empty(), "premise: the tree is clean after the commit, but has {left:?}");
    }

    /// Every untracked path `git status` reports, as git spells it.
    pub fn untracked(&self) -> Vec<String> {
        self.porcelain()
            .lines()
            .filter_map(|line| line.strip_prefix("?? "))
            .map(str::to_owned)
            .collect()
    }

    pub fn porcelain(&self) -> String {
        let out = self.git(&["status", "--porcelain", "--untracked-files=all"]);
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// Create each of `paths` (relative to the repository) that is missing as
    /// an empty file, leaving what init wrote, such as the manifest, alone.
    pub fn touch(&self, paths: &[String]) {
        for rel in paths {
            let path = self.repo.join(rel);
            if path.exists() {
                continue;
            }
            fs::create_dir_all(path.parent().expect("a fixture has a parent"))
                .expect("the fixture's directory is created");
            fs::write(&path, "").expect("the fixture is written");
        }
    }

    /// Which of `paths` git ignores, as `git check-ignore` lists them.
    pub fn ignored_among(&self, paths: &[String]) -> Vec<String> {
        let mut args = vec!["check-ignore", "--"];
        args.extend(paths.iter().map(String::as_str));
        let out = self.git_raw(&args);
        // 0: some are ignored, 1: none is; anything else is git refusing.
        assert!(
            matches!(out.status.code(), Some(0 | 1)),
            "`git check-ignore` failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).lines().map(str::to_owned).collect()
    }

    /// The `.gitignore` at `dir`, relative to the repository, line by line.
    pub fn ignore_lines(&self, dir: &str) -> Vec<String> {
        let path = self.repo.join(dir).join(".gitignore");
        fs::read_to_string(&path)
            .unwrap_or_else(|err| panic!("{} should be readable: {err}", path.display()))
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

/// An untracked path a lock rule exists for: a lock file, or anything rhei
/// keeps in an execution root's `.rhei/`. §FS-rhei-init.3.1
pub fn is_lock_or_rhei_state(path: &str) -> bool {
    path.ends_with(".lock") || path.starts_with(".rhei/") || path.contains("/.rhei/")
}

/// Lay every path as a file, then require that every `expected_ignored` path
/// is ignored and no `authored` path is, naming the paths that break either
/// half. §FS-rhei-init.3.1
pub fn assert_rule_set(scratch: &Scratch, expected_ignored: &[String], authored: &[String]) {
    let mut all: Vec<String> = expected_ignored.to_vec();
    all.extend(authored.iter().cloned());
    scratch.touch(&all);
    let ignored = scratch.ignored_among(&all);
    let not_ignored: Vec<&String> =
        expected_ignored.iter().filter(|p| !ignored.contains(p)).collect();
    let hidden: Vec<&String> = authored.iter().filter(|p| ignored.contains(p)).collect();
    assert!(
        not_ignored.is_empty() && hidden.is_empty(),
        "the seeded rules must ignore every lock file rhei keeps and no authored file.\n\
         lock files NOT ignored (untracked, `git add -A` commits them): {not_ignored:?}\n\
         authored files ignored: {hidden:?}\n\
         `git status --porcelain --untracked-files=all`:\n{}",
        scratch.porcelain()
    );
}
