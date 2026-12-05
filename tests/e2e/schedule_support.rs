//! Fixtures for `rhei schedule`: a private directory workspace whose every
//! worker is a sentinel that leaves a marker if it is ever started, and a
//! reader for the projection's step lines. §FS-rhei-schedule.1 §FS-rhei-schedule.5

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::*;

/// A projection workspace: `dir/ws` is the plan, `dir/states.yaml` its machine,
/// and `dir/sentinel-ran` appears if any agent, program or callback starts.
pub struct ScheduleFixture {
    pub dir: TestDir,
    pub workspace: PathBuf,
    pub machine: PathBuf,
}

impl ScheduleFixture {
    /// `machine` may say `{sentinel_cli}` where a `cli:` callback or a
    /// string-form program goes. Each of `tasks` is a task file of its own, so
    /// `--parallel` is not serialized by a shared plan file (§FS-rhei-run.2.5).
    pub fn new(prefix: &str, machine: &str, tasks: &[&str]) -> Self {
        let dir = unique_temp_dir(prefix);
        let sentinel = write_python_agent(
            &dir,
            "sentinel.py",
            "write(pathlib.Path(__file__).parent / 'sentinel-ran', 'ran\\n')\n",
        );
        let workspace = dir.join("ws");
        fs::create_dir_all(workspace.join("tasks")).expect("create workspace");
        fs::write(workspace.join("index.rhei.md"), "# Rhei: Schedule fixture\n")
            .expect("write index");
        for (n, task) in tasks.iter().enumerate() {
            fs::write(workspace.join(format!("tasks/{:02}-task.md", n + 1)), task)
                .expect("write task file");
        }
        let settings = workspace.join(".agent-grounds/rhei");
        fs::create_dir_all(&settings).expect("create settings directory");
        let body = format!(
            r#"{{"defaults": {{"agent": "sentinel"}},
  "agents": {{"sentinel": {{"command": {command}, "prompt_flag": "--prompt", "family": "claude-code", "timeout": "5m"}}}}}}"#,
            command = fixture_command(&sentinel),
        );
        fs::write(settings.join("settings.json"), body).expect("write settings");
        let cli = serde_json::to_string(&format!("cli:{}", fixture_command_line(&sentinel)))
            .expect("callback should serialize");
        let machine_text = machine
            .replace("{sentinel_cli}", &cli)
            .replace("{sentinel_program}", &fixture_command(&sentinel));
        let machine = write_fixture_file(&dir, "states.yaml", &machine_text);
        // `rhei_command` creates the isolated home's state directory; create it
        // first so a before/after snapshot sees only what the command wrote.
        fs::create_dir_all(isolated_home_for(&workspace).join("state")).expect("home state");
        // A projection of an invalid plan fails for that reason alone, so the
        // fixture proves it is a plan first. §FS-rhei-schedule.4
        assert_success(&run_cli("validate", &workspace, &machine, &[]));
        Self { dir, workspace, machine }
    }

    pub fn schedule(&self, args: &[&str]) -> CliRun {
        run_cli("schedule", &self.workspace, &self.machine, args)
    }

    pub fn sentinel_ran(&self) -> bool {
        self.dir.join("sentinel-ran").exists()
    }
}

/// Every file and directory under `root`, with each file's bytes: what a
/// read-only command must leave exactly as it found it.
pub fn tree_with_dirs(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    fn visit(base: &Path, at: &Path, out: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
        let Ok(entries) = fs::read_dir(at) else { return };
        for entry in entries.map_while(Result::ok) {
            let path = entry.path();
            let key = path.strip_prefix(base).expect("path below root").to_path_buf();
            if path.is_dir() {
                out.insert(key, None);
                visit(base, &path, out);
            } else {
                out.insert(key, Some(fs::read(&path).expect("read snapshot file")));
            }
        }
    }
    let mut out = BTreeMap::new();
    visit(root, root, &mut out);
    out
}

/// One projected invocation: `<n> (assumed) <kind> <worker> <task> <state> …`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub kind: String,
    pub worker: String,
    pub task: String,
    pub state: String,
    pub line: String,
}

/// The step lines of a projection, in the order printed. §FS-rhei-schedule.1
pub fn steps(stdout: &str) -> Vec<Step> {
    stdout
        .lines()
        .filter_map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            let numbered = words.first()?.parse::<u32>().is_ok();
            (numbered && words.get(1) == Some(&"(assumed)") && words.len() >= 6).then(|| Step {
                kind: words[2].to_string(),
                worker: words[3].to_string(),
                task: words[4].to_string(),
                state: words[5].to_string(),
                line: line.to_string(),
            })
        })
        .collect()
}

/// The `batch <n> (assumed): …` admission lines. §FS-rhei-schedule.1
pub fn batches(stdout: &str) -> Vec<String> {
    stdout.lines().filter(|line| line.starts_with("batch ")).map(str::to_string).collect()
}

/// The closing line: the last line that begins `(assumed)`.
pub fn closing(stdout: &str) -> String {
    stdout
        .lines()
        .rfind(|line| line.starts_with("(assumed)"))
        .unwrap_or_else(|| {
            panic!("the projection ends with an `(assumed)` closing line:\n{stdout}")
        })
        .to_string()
}
