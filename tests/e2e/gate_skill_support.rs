//! What `rhei install-skills` writes for the state-machine writer, read the way
//! the tests of the `gate:` block reference need it: every target's file, the
//! installed `references/gate.md`, its prose without code blocks, its tables,
//! and the placeholders a line names.
//! §FS-rhei-state-machine-writer.3.5 §FS-rhei-install-skills.3

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::*;

pub const SKILL: &str = "rhei-state-machine-writer";

/// Every target `--agent all` writes, the file it writes the skill to under
/// `HOME`, and whether it takes the skill as a directory with `references/`.
/// §FS-rhei-install-skills.3 §FS-rhei-install-skills.4.8
pub const TARGETS: [(&str, &str, bool); 8] = [
    ("claude-code", ".claude/skills/rhei-state-machine-writer/SKILL.md", true),
    ("codex", ".agents/skills/rhei-state-machine-writer/SKILL.md", true),
    ("cursor", ".cursor/rules/rhei-state-machine-writer.mdc", false),
    ("windsurf", ".windsurfrules", false),
    ("copilot", ".github/copilot-instructions.md", false),
    ("kilocode", ".kilocode/rules/rhei-state-machine-writer.md", false),
    ("pi", ".pi/rules/rhei-state-machine-writer.md", false),
    ("antigravity", ".antigravity/rules/rhei-state-machine-writer.md", false),
];

/// The block's six fields, in the order the spec gives them. §FS-rhei-gate-brief.1
pub const GATE_FIELDS: [&str; 6] =
    ["title", "summary", "display", "request", "questions", "routes"];

/// What `display` and `request` take. §FS-rhei-gate-brief.1.1
pub const PATH_PLACEHOLDERS: [&str; 4] = ["{task_id}", "{task_id_local}", "{rhei_id}", "{state}"];

/// What `title` and `summary` take besides [`PATH_PLACEHOLDERS`]. §FS-rhei-gate-brief.1.1
pub const PROSE_PLACEHOLDERS: [&str; 4] =
    ["{task_title}", "{plan_title}", "{plan_path}", "{meta.<key>}"];

/// Words a sentence uses to say something is not allowed.
pub const REFUSALS: [&str; 8] =
    ["not", "never", "refus", "reject", "cannot", "can't", "error", "invalid"];

/// The state-machine writer, installed for every target into a fresh `HOME`
/// from a directory outside any checkout, the way a user installs it.
pub fn install_for_every_target() -> TestDir {
    let home = unique_temp_dir("gate-skill-home");
    let cwd = unique_temp_dir("gate-skill-cwd");
    let mut cmd = rhei_command(&*home);
    cmd.current_dir(&*cwd).args(["install-skills", "--agent", "all", "--skills", SKILL]);
    let result = CliRun::from(&cmd.output().expect("rhei install-skills should run"));
    assert_success(&result);
    home
}

/// The installed skill directories: those of the targets that take `references/`.
pub fn skill_dirs(home: &Path) -> Vec<(&'static str, PathBuf)> {
    TARGETS
        .iter()
        .filter(|(_, _, dir)| *dir)
        .map(|(agent, path, _)| {
            (*agent, home.join(path).parent().expect("SKILL.md sits in its skill dir").into())
        })
        .collect()
}

/// The installed `references/gate.md` of one skill directory, or a failure
/// that says the reference is missing. §FS-rhei-state-machine-writer.3.5
pub fn gate_reference(agent: &str, skill_dir: &Path) -> String {
    let path = skill_dir.join("references/gate.md");
    fs::read_to_string(&path).unwrap_or_else(|err| {
        let shipped: Vec<String> = walk_files(skill_dir)
            .iter()
            .map(|file| file.strip_prefix(skill_dir).unwrap_or(file).display().to_string())
            .collect();
        panic!(
            "{agent}: the installed {SKILL} skill has no {} ({err}); it installed {shipped:?}",
            path.display()
        )
    })
}

fn walk_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(walk_files(&path));
        } else {
            files.push(path);
        }
    }
    files.sort();
    files
}

/// `text` without its fenced code blocks: what the document says in prose.
pub fn prose(text: &str) -> String {
    let mut out = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if !fenced {
            out.push(line);
        }
    }
    out.join("\n")
}

/// The paragraphs of `text`, lists and tables included, each as one string:
/// the runs of lines between blank lines.
pub fn blocks(text: &str) -> Vec<String> {
    text.split("\n\n")
        .map(|block| block.trim().to_string())
        .filter(|block| !block.is_empty())
        .collect()
}

/// The statements of `text`: each paragraph, list item and table row, with a
/// wrapped line joined to the one it continues.
pub fn items(text: &str) -> Vec<String> {
    let mut items = Vec::new();
    for block in blocks(text) {
        let mut current = String::new();
        for line in block.lines() {
            let trimmed = line.trim_start();
            let starts_item = trimmed.starts_with('|')
                || trimmed.starts_with("- ")
                || trimmed.starts_with("* ")
                || trimmed
                    .split_once(". ")
                    .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
            if starts_item && !current.is_empty() {
                items.push(std::mem::take(&mut current));
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(trimmed);
        }
        if !current.is_empty() {
            items.push(current);
        }
    }
    items
}

/// Whether one statement of the prose holds every one of `all` (matched case
/// insensitively) and, when `any` is non-empty, at least one of `any`.
pub fn some_item_says(prose_text: &str, all: &[&str], any: &[&str]) -> bool {
    items(prose_text).iter().any(|item| {
        let lower = item.to_lowercase();
        all.iter().all(|term| lower.contains(&term.to_lowercase()))
            && (any.is_empty() || any.iter().any(|term| lower.contains(&term.to_lowercase())))
    })
}

/// Whether `text` names the `gate:` key: `gate:` not part of a longer word.
pub fn names_gate_key(text: &str) -> bool {
    text.match_indices("gate:").any(|(at, _)| {
        text[..at]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
    })
}

/// The rows of the table that holds a `` `display` `` row, by the backticked
/// name in each row's first cell. §FS-rhei-state-machine-writer.3.5.1
pub fn field_rows(reference: &str) -> Vec<(String, String)> {
    let tables =
        reference.split('\n').fold(vec![Vec::new()], |mut tables: Vec<Vec<&str>>, line| {
            if line.trim_start().starts_with('|') {
                tables.last_mut().expect("one table at least").push(line.trim());
            } else if !tables.last().expect("one table at least").is_empty() {
                tables.push(Vec::new());
            }
            tables
        });
    tables
        .iter()
        .map(|table| table.iter().filter_map(|row| Some((first_cell_name(row)?, row.to_string()))))
        .map(Iterator::collect::<Vec<_>>)
        .find(|rows| rows.iter().any(|(name, _)| name == "display"))
        .unwrap_or_default()
}

fn first_cell_name(row: &str) -> Option<String> {
    let cell = row.trim_start_matches('|').split('|').next()?.trim();
    let name = cell.strip_prefix('`')?.strip_suffix('`')?;
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
        .then(|| name.to_string())
}

/// Every placeholder `text` names: an identifier in braces, or `{meta.<key>}`.
pub fn placeholders(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        rest = &rest[open + 1..];
        let Some(close) = rest.find('}') else { break };
        let inner = &rest[..close];
        let identifier = !inner.is_empty()
            && inner.chars().all(|c| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit());
        if identifier || inner == "meta.<key>" {
            found.insert(format!("{{{inner}}}"));
        }
    }
    found
}

/// The backticked names a refusal lists after `expected`, as serde words them:
/// ``expected one of `a`, `b` `` or ``expected `a` or `b` ``.
pub fn expected_names(stderr: &str) -> Vec<String> {
    let after = stderr
        .split_once("expected ")
        .unwrap_or_else(|| panic!("the refusal lists what it expected:\n{stderr}"))
        .1;
    let listed = after.split(" at line").next().unwrap_or(after);
    listed.split('`').skip(1).step_by(2).map(str::to_string).collect()
}

/// Whether `rhei states` accepts the machine at `path`.
pub fn load_machine(path: &Path) -> CliRun {
    let home = unique_temp_dir("gate-skill-states-home");
    let mut cmd = rhei_command(&*home);
    cmd.current_dir(path.parent().expect("a machine sits in a directory"))
        .arg("states")
        .arg("--state-machine")
        .arg(path);
    CliRun::from(&cmd.output().expect("rhei states should run"))
}
