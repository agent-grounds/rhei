//! What `rhei install-skills --dry-run` says, as against what it does: a
//! preview that wrote nothing must not end the way the real install ends.
//! §FS-rhei-install-skills.4.6

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::{unique_temp_dir, CliRun, TestDir};

/// Every skill the binary carries, which is what an install with no
/// `--skills` writes. §FS-rhei-install-skills.4.3
const SKILLS: [&str; 4] =
    ["rhei-plan-writer", "rhei-plan-worker", "rhei-state-machine-writer", "rhei-template-writer"];

/// The real install's hint after an `--agent all` fan-out, which a dry run
/// must not print. §FS-rhei-install-skills.4.6.4
const REAL_FAN_OUT_HINT: &str = "That was every supported agent (the `--agent` default). \
     Use `--agent <name>` to write only the one you use, or `--uninstall` to remove these again.";

/// A fresh project whose root a `package.json` marks, so `--local` resolves
/// there, and a HOME of its own beside it.
struct Fixture {
    home: TestDir,
    project: TestDir,
}

impl Fixture {
    fn new(label: &str) -> Self {
        let home = unique_temp_dir(&format!("install-dry-{label}-home"));
        let project = unique_temp_dir(&format!("install-dry-{label}-project"));
        fs::write(project.join("package.json"), "{}\n").expect("write the project marker");
        // `rhei_command` makes this on every spawn; make it before any snapshot.
        fs::create_dir_all(home.join("state")).expect("create the state dir");
        Fixture { home, project }
    }

    /// `rhei install-skills <args>` run from the project, under this HOME.
    fn run(&self, args: &[&str]) -> CliRun {
        let mut cmd = super::rhei_command(&*self.home);
        cmd.current_dir(&*self.project);
        cmd.arg("install-skills").args(args);
        CliRun::from(&cmd.output().expect("rhei command should run"))
    }

    /// Every entry under the project and under HOME, with its kind and size.
    fn snapshot(&self) -> BTreeMap<PathBuf, (bool, u64)> {
        let mut entries = BTreeMap::new();
        collect(&self.project, &mut entries);
        collect(&self.home, &mut entries);
        entries
    }
}

fn collect(dir: &Path, entries: &mut BTreeMap<PathBuf, (bool, u64)>) {
    for entry in fs::read_dir(dir).expect("read a fixture directory") {
        let path = entry.expect("read a fixture entry").path();
        let meta = fs::symlink_metadata(&path).expect("stat a fixture entry");
        entries.insert(path.clone(), (meta.is_dir(), meta.len()));
        if meta.is_dir() {
            collect(&path, entries);
        }
    }
}

/// The run's stdout with what is wrong with it, for an assertion's message.
fn shown(run: &CliRun) -> String {
    format!("stdout:\n{}\nstderr:\n{}", run.stdout, run.stderr)
}

/// The last `n` non-empty lines of stdout, oldest first.
fn tail(run: &CliRun, n: usize) -> Vec<&str> {
    let lines: Vec<&str> = run.stdout.lines().filter(|line| !line.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(n)..].to_vec()
}

/// Under `--dry-run` every line inside an agent's block (the indented ones) is
/// a `[dry-run] would …` preview, and no line anywhere carries `✓`.
/// §FS-rhei-install-skills.4.6.1
fn assert_only_previews(run: &CliRun) {
    for line in run.stdout.lines().filter(|line| line.starts_with("  ")) {
        assert!(
            line.trim_start().starts_with("[dry-run] would "),
            "a dry run's agent line must be a `[dry-run] would …` preview, got {line:?}\n{}",
            shown(run)
        );
    }
    assert!(!run.stdout.contains('✓'), "a dry run marks nothing as done\n{}", shown(run));
}

/// The ticket's own transcript: in a fresh project the dry run wrote nothing,
/// then reported `✓ …/CLAUDE.md — registered 4 skills` as if it had.
/// §FS-rhei-install-skills.4.6.1
#[test]
#[ignore = "red until #895: a dry run prints `✓ …/CLAUDE.md — registered 4 skills`; implement removes this"]
fn a_dry_install_prints_only_previews_and_writes_nothing() {
    let fixture = Fixture::new("previews");
    let before = fixture.snapshot();

    let run = fixture.run(&["--dry-run", "--local", "--agent", "claude-code"]);

    assert!(run.status.success(), "the dry run should succeed\n{}", shown(&run));
    assert_eq!(fixture.snapshot(), before, "a dry run writes nothing\n{}", shown(&run));
    assert!(run.stdout.contains("[dry-run] would copy"), "it still previews\n{}", shown(&run));
    assert!(!run.stdout.contains("— registered"), "no registration is reported\n{}", shown(&run));
    assert_only_previews(&run);
}

/// The registration the real install reports as done is previewed, with the
/// same count and file. §FS-rhei-install-skills.4.6.2
#[test]
#[ignore = "red until #895: a dry run reports the registration as done, not as `would register`; implement removes this"]
fn a_dry_install_previews_the_registration_with_its_count() {
    let fixture = Fixture::new("register");

    let run = fixture.run(&["--dry-run", "--local", "--agent", "claude-code"]);

    assert!(run.status.success(), "the dry run should succeed\n{}", shown(&run));
    // The path as rhei spelled it, so a symlinked TMPDIR cannot make it differ.
    let claude_md = Path::new(".claude").join("CLAUDE.md").display().to_string();
    let lines: Vec<&str> = run.stdout.lines().collect();
    let at = lines.iter().position(|line| {
        line.strip_prefix("  [dry-run] would update ")
            .is_some_and(|path| path.ends_with(&claude_md))
    });
    let at = at.unwrap_or_else(|| panic!("the update of CLAUDE.md is previewed\n{}", shown(&run)));
    let path = &lines[at]["  [dry-run] would update ".len()..];
    let register = format!("  [dry-run] would register {} skills in {path}", SKILLS.len());
    assert_eq!(
        lines.get(at + 1).copied(),
        Some(register.as_str()),
        "the registration's preview follows the update's, naming the same file\n{}",
        shown(&run)
    );
}

/// The closing line was the real install's verbatim, so a caller reading the
/// tail, or grepping for `Installed rhei skills`, took the preview for an
/// install. Local and global differ only in `locally`. §FS-rhei-install-skills.4.6.3
#[test]
#[ignore = "red until #895: a dry run closes `Installed rhei skills locally for 1 agent.`; implement removes this"]
fn a_dry_install_closes_saying_nothing_was_changed() {
    for (scope, local) in [("locally ", true), ("", false)] {
        let fixture = Fixture::new(if local { "close-local" } else { "close-global" });
        let mut args = vec!["--dry-run", "--agent", "claude-code"];
        if local {
            args.push("--local");
        }

        let run = fixture.run(&args);

        assert!(run.status.success(), "the dry run should succeed\n{}", shown(&run));
        let closing =
            format!("Dry run: would install rhei skills {scope}for 1 agent; nothing was changed.");
        assert_eq!(tail(&run, 1), [closing.as_str()], "the closing line\n{}", shown(&run));
        assert!(
            !run.stdout.lines().any(|line| line.starts_with("Installed rhei skills")),
            "a dry run never closes the way an install does\n{}",
            shown(&run)
        );
    }
}

/// The uninstall preview said `✓ uninstalled` and `Uninstalled rhei skills
/// locally for 1 agent.` with every skill still in place.
/// §FS-rhei-install-skills.4.6.1 §FS-rhei-install-skills.4.6.3
#[test]
#[ignore = "red until #895: an uninstall dry run prints `✓ uninstalled` and `Uninstalled rhei skills …`; implement removes this"]
fn a_dry_uninstall_removes_nothing_and_says_so() {
    let fixture = Fixture::new("uninstall");
    let install = fixture.run(&["--local", "--agent", "claude-code"]);
    assert!(install.status.success(), "the real install should succeed\n{}", shown(&install));
    let before = fixture.snapshot();

    let run = fixture.run(&["--uninstall", "--dry-run", "--local", "--agent", "claude-code"]);

    assert!(run.status.success(), "the dry run should succeed\n{}", shown(&run));
    assert_eq!(fixture.snapshot(), before, "a dry run removes nothing\n{}", shown(&run));
    for skill in SKILLS {
        let installed = fixture.project.join(".claude/skills").join(skill).join("SKILL.md");
        assert!(installed.exists(), "{skill} is still installed\n{}", shown(&run));
    }
    assert!(run.stdout.contains("[dry-run] would remove"), "it still previews\n{}", shown(&run));
    assert_only_previews(&run);
    assert_eq!(
        tail(&run, 1),
        ["Dry run: would uninstall rhei skills locally for 1 agent; nothing was changed."],
        "the closing line\n{}",
        shown(&run)
    );
    assert!(
        !run.stdout.lines().any(|line| line.starts_with("Uninstalled rhei skills")),
        "a dry run never closes the way an uninstall does\n{}",
        shown(&run)
    );
}

/// The `--agent all` default: no agent's block claims a write, and neither the
/// closing line nor the hint after it points at files that were never written.
/// §FS-rhei-install-skills.4.6.3 §FS-rhei-install-skills.4.6.4
#[test]
#[ignore = "red until #895: the default fan-out's dry run closes `Installed rhei skills locally for 8 agents.` and offers `--uninstall`; implement removes this"]
fn a_dry_fan_out_install_claims_no_write_for_any_agent() {
    let fixture = Fixture::new("fan-out");
    let before = fixture.snapshot();

    let run = fixture.run(&["--dry-run", "--local"]);

    assert!(run.status.success(), "the dry run should succeed\n{}", shown(&run));
    assert_eq!(fixture.snapshot(), before, "a dry run writes nothing\n{}", shown(&run));
    assert_only_previews(&run);
    assert_eq!(
        tail(&run, 2),
        [
            "Dry run: would install rhei skills locally for 8 agents; nothing was changed.",
            "That was a preview for every supported agent (the `--agent` default). \
             Use `--agent <name>` to write only the one you use.",
        ],
        "the closing line, then the preview's own hint\n{}",
        shown(&run)
    );
    assert!(!run.stdout.contains(REAL_FAN_OUT_HINT), "not the install's hint\n{}", shown(&run));
}

/// The fan-out uninstall preview printed `✓ uninstalled` for all eight agents.
/// §FS-rhei-install-skills.4.6.1 §FS-rhei-install-skills.4.6.4
#[test]
#[ignore = "red until #895: the default fan-out's uninstall dry run prints `✓ uninstalled` per agent; implement removes this"]
fn a_dry_fan_out_uninstall_claims_no_removal_for_any_agent() {
    let fixture = Fixture::new("fan-out-uninstall");
    let install = fixture.run(&["--local"]);
    assert!(install.status.success(), "the real install should succeed\n{}", shown(&install));
    let before = fixture.snapshot();

    let run = fixture.run(&["--uninstall", "--dry-run", "--local"]);

    assert!(run.status.success(), "the dry run should succeed\n{}", shown(&run));
    assert_eq!(fixture.snapshot(), before, "a dry run removes nothing\n{}", shown(&run));
    assert_only_previews(&run);
    assert_eq!(
        tail(&run, 1),
        ["Dry run: would uninstall rhei skills locally for 8 agents; nothing was changed."],
        "the closing line, and no hint after it\n{}",
        shown(&run)
    );
}

/// The guard on the other half of the point: a real install keeps its result
/// lines and its hint word for word. Green today, and it stays green.
/// §FS-rhei-install-skills.4.6
#[test]
fn a_real_install_keeps_its_result_lines() {
    let fixture = Fixture::new("real");

    let run = fixture.run(&["--local"]);

    assert!(run.status.success(), "the install should succeed\n{}", shown(&run));
    let claude_md = Path::new(".claude").join("CLAUDE.md");
    let registered = format!("{} — registered {} skills", claude_md.display(), SKILLS.len());
    assert!(
        run.stdout.lines().any(|line| line.starts_with("  ✓ ") && line.ends_with(&registered)),
        "the registration is reported as done\n{}",
        shown(&run)
    );
    assert_eq!(
        tail(&run, 2),
        ["Installed rhei skills locally for 8 agents.", REAL_FAN_OUT_HINT],
        "the install's closing line and hint\n{}",
        shown(&run)
    );

    let run = fixture.run(&["--uninstall", "--local", "--agent", "claude-code"]);

    assert!(run.status.success(), "the uninstall should succeed\n{}", shown(&run));
    assert!(run.stdout.lines().any(|line| line == "  ✓ uninstalled"), "{}", shown(&run));
    assert_eq!(tail(&run, 1), ["Uninstalled rhei skills locally for 1 agent."], "{}", shown(&run));
}
