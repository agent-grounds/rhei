//! Program-only fixture ported from the rhei.118 reproducer for #653.
//! §FS-rhei-transition-cmd.3.4 §FS-rhei-run.3

use super::provider_limit_support::RunningChild;
use super::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub(super) struct BudgetFixture {
    pub dir: TestDir,
    pub member: PathBuf,
    pub input: PathBuf,
    pub task_file: PathBuf,
    pub machine: PathBuf,
    pub id: &'static str,
}

impl BudgetFixture {
    pub fn new(project: bool) -> Self {
        let dir = unique_temp_dir("issue-653-live-gate-budget");
        let member = if project { dir.join("ticket") } else { dir.to_path_buf() };
        fs::create_dir_all(&member).unwrap();
        let tasks = "### Task 1: The gated ticket\n**State:** work\n\n\
                     ### Task 2: Keep the run alive\n**State:** keepalive\n";
        let (input, task_file, id) = if project {
            write_fixture_file(&dir, "index.panta.md", "# Panta: Budget release\n");
            write_fixture_file(&member, "index.rhei.md", "# Rhei: Ticket\n");
            fs::create_dir_all(member.join("tasks")).unwrap();
            let task_file = write_fixture_file(&member, "tasks/01-ticket.md", tasks);
            (member.clone(), task_file, "ticket.1")
        } else {
            let plan = write_fixture_file(
                &member,
                "plan.rhei.md",
                &format!("# Rhei: Budget release\n\n## Tasks\n\n{tasks}"),
            );
            (plan.clone(), plan, "plan.1")
        };
        // These Python scripts run as programs, without an agent transport.
        let work = write_python_agent(
            &member,
            "work.py",
            "append(pathlib.Path(__file__).parent / 'visits.txt', 'visit\\n')\n",
        );
        let keepalive = write_python_agent(
            &member,
            "keepalive.py",
            "if not (pathlib.Path(__file__).parent / 'finish').exists():\n    sys.exit(75)\n\
             result('keepalive finished\\n')\n",
        );
        let machine = write_fixture_file(
            &member,
            "states.yaml",
            &format!(
                r#"name: live-gate-budget
version: 1
states:
  work:
    description: Counted program
    visits: 2
    program:
      command: {work}
    program_timeout: {FIXTURE_MARGIN}
  human-review:
    description: Budget exhausted
    gating: true
  keepalive:
    description: Keep the same run alive
    program:
      command: {keepalive}
    program_timeout: {FIXTURE_MARGIN}
    poll:
      interval: 1s
      max_attempts: 600
  plain:
    description: Unbudgeted destination
  completed:
    description: Done
    final: true
  cancelled:
    description: Abandoned
    final: true
transitions:
  - {{ from: work, to: human-review, condition: visitCount >= visits }}
  - {{ from: work, to: work }}
  - {{ from: human-review, to: work }}
  - {{ from: human-review, to: plain }}
  - {{ from: plain, to: work }}
  - {{ from: keepalive, to: keepalive, exit_code: 75 }}
  - {{ from: keepalive, to: completed, exit_code: 0 }}
  - {{ from: "*", to: cancelled }}
profiles:
  default:
    initial: work
    allowed: [work, human-review, keepalive, plain, completed, cancelled]
node_policy:
  root: default
  default: default
"#,
                work = fixture_command(&work),
                keepalive = fixture_command(&keepalive),
            ),
        );
        Self { dir, member, input, task_file, machine, id }
    }

    pub fn command(&self) -> Command {
        let mut cmd = rhei_command(self.dir.join(".home"));
        cmd.current_dir(&*self.dir)
            .env("XDG_CONFIG_HOME", self.dir.join(".home/config"))
            .stdin(Stdio::null());
        cmd
    }

    pub fn start(&self, input: &Path, name: &str) -> RunningChild {
        self.start_with_args(input, name, &[])
    }

    pub fn start_with_args(&self, input: &Path, name: &str, args: &[&str]) -> RunningChild {
        let mut cmd = self.command();
        cmd.arg("run").arg(input).arg("--no-tui").args(args);
        RunningChild::spawn(&mut cmd, &self.dir, name)
    }

    pub fn add_sibling(&self) -> PathBuf {
        let other = self.dir.join("other");
        fs::create_dir_all(other.join("tasks")).unwrap();
        write_fixture_file(&other, "index.rhei.md", "# Rhei: Other\n");
        fs::copy(&self.task_file, other.join("tasks/01-ticket.md")).unwrap();
        let mut machine = fs::read_to_string(&self.machine).unwrap();
        for script in ["work.py", "keepalive.py"] {
            fs::copy(self.member.join(script), other.join(script)).unwrap();
            machine = machine.replace(
                &fixture_command(&self.member.join(script)),
                &fixture_command(&other.join(script)),
            );
        }
        fs::write(other.join("states.yaml"), machine).unwrap();
        other
    }

    pub fn transition(&self, input: &Path, from: &str, to: &str) -> CliRun {
        let output = self
            .command()
            .arg("transition")
            .arg(input)
            .args(["--task", self.id, "--from", from, "--to", to])
            .output()
            .unwrap();
        CliRun::from(&output)
    }

    /// A live release must report an exited scheduler before checking its advisory.
    /// §FS-rhei-transition-cmd.3.4 §REQ-cross-platform.4.1
    pub fn transition_live(
        &self,
        run: &mut RunningChild,
        input: &Path,
        from: &str,
        to: &str,
    ) -> CliRun {
        wait_for_budget_run(run, "live gate release", || true);
        let release = self.transition(input, from, to);
        wait_for_budget_run(run, "live gate-release advisory", || true);
        release
    }

    pub fn visits(&self) -> usize {
        fs::read_to_string(self.member.join("visits.txt")).unwrap_or_default().lines().count()
    }

    /// Publish the complete machine before the scheduler can reload it. §REQ-cross-platform.4.1
    pub fn raise_budget(&self) {
        let machine = fs::read_to_string(&self.machine).unwrap();
        let staged = self.machine.with_extension("yaml.tmp");
        fs::write(&staged, machine.replace("visits: 2", "visits: 5")).unwrap();
        // Rename replaces the destination on Windows too; wait out open-handle refusals.
        rhei_core::open_handle::wait_out(|| fs::rename(&staged, &self.machine)).unwrap();
    }

    pub fn gated(&self) -> bool {
        fs::read_to_string(&self.task_file).unwrap().contains("**State:** human-review")
    }

    pub fn set_source(&self, from: &str) {
        let text = fs::read_to_string(&self.task_file).unwrap();
        let state = text.lines().find(|line| line.starts_with("**State:**")).unwrap();
        fs::write(&self.task_file, text.replacen(state, &format!("**State:** {from}"), 1)).unwrap();
    }

    pub fn descriptor(&self, root: &Path) -> serde_json::Value {
        serde_json::from_str(&fs::read_to_string(root.join("runtime/run.json")).unwrap()).unwrap()
    }
}

/// Reject observed exit before accepting even a persistent gate/visits predicate.
/// §REQ-cross-platform.4.1
pub(super) fn wait_for_budget_run(
    run: &mut RunningChild,
    label: &str,
    mut predicate: impl FnMut() -> bool,
) {
    // Execution margin, not a timeout whose expiry is under test. §REQ-cross-platform.8
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let status = run.child().try_wait().unwrap();
        assert!(status.is_none(), "run exited {status:?} before {label}; {}", run.output());
        if predicate() {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {label}; {}", run.output());
        std::thread::sleep(Duration::from_millis(25));
    }
}

pub(super) fn finish_budget_run(run: &mut RunningChild) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        if let Some(status) = run.child().try_wait().unwrap() {
            assert!(status.success(), "run failed {status}; {}", run.output());
            return;
        }
        assert!(Instant::now() < deadline, "run did not finish; {}", run.output());
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// A held OS lock models activity; the same file left unlocked models a stale record.
/// Either way the guard frees it on drop. §REQ-test-isolation.8
pub(super) fn run_lock(root: &Path, held: bool) -> HeldLock {
    fs::create_dir_all(root.join(".rhei")).unwrap();
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .read(true)
        .write(true)
        .open(root.join(".rhei/run.lock"))
        .unwrap();
    if held {
        HeldLock::try_exclusive(file, "hold run lock")
    } else {
        HeldLock::unlocked(file)
    }
}

pub(super) fn assert_release_success(release: &CliRun, id: &str, from: &str, to: &str) {
    assert_success(release);
    assert_eq!(release.stdout, format!("Task {id} transitioned: '{from}' → '{to}'\n"));
}

pub(super) fn assert_advisory(release: &CliRun, id: &str, root: &Path, run_id: Option<&str>) {
    let text = &release.stderr;
    assert!(
        text.contains("held machine"),
        "missing live gate-release advisory about the held machine/old visits budget; stderr: {text:?}"
    );
    for part in [
        id,
        "work",
        "visits",
        "old",
        "validat",
        "release",
        "adopt",
        "rhei transition",
        "gated",
        "rhei run",
    ] {
        assert!(text.contains(part), "advisory is missing {part:?}: {text}");
    }
    if run_id.is_some() && cfg!(unix) {
        assert!(text.contains("rhei stop"), "live descriptor must offer stop: {text}");
    } else {
        assert!(text.contains("rhei stop") || text.contains("Ctrl-C"), "missing recovery: {text}");
    }
    assert!(text.contains("may") || text.contains("can"), "risk must be conditional: {text}");
    // The advisory prints the resolved root; temp_dir() may spell it another way.
    let root = rhei_core::platform::canonical_path(root).unwrap();
    assert!(
        text.contains(&root.display().to_string()) || run_id.is_some_and(|id| text.contains(id)),
        "advisory must identify the relevant run or execution root: {text}"
    );
}

pub(super) fn assert_no_advisory(release: &CliRun) {
    for text in [&release.stdout, &release.stderr] {
        for part in ["held machine", "old visits", "rhei stop"] {
            assert!(!text.contains(part), "unexpected live gate-release advisory: {text}");
        }
    }
}
