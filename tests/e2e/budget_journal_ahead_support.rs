//! Portable #798 fixture: legitimate transitions, then restoration of a saved
//! witness. No redirected state home or inherited run membership is involved.
// §FS-rhei-budgets.5.4.4 §FS-rhei-budgets.10

use super::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

pub(super) struct World {
    _dir: TestDir,
    pub project: PathBuf,
    pub authority: PathBuf,
    pub journal: PathBuf,
    pub witness: PathBuf,
    pub old_witness: Vec<u8>,
    home: PathBuf,
    machine: PathBuf,
}

pub(super) fn read(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

pub(super) fn rows(bytes: &[u8]) -> Vec<Value> {
    bytes
        .split(|b| *b == b'\n')
        .filter(|b| !b.is_empty())
        .map(|line| serde_json::from_slice(line).expect("whole JSON receipt"))
        .collect()
}

pub(super) fn said(out: &Output) -> String {
    format!("{}{}", stdout(out), stderr(out))
}

impl World {
    pub fn new() -> Self {
        let dir = unique_temp_dir("rhei-798-journal-ahead");
        // Apostrophes and spaces exercise the actual offered commands on all hosts.
        let project = dir.join("project's work");
        let home = dir.join("operator's home");
        let authority = home.join("state/rhei/budget-authority");
        fs::create_dir_all(project.join("work/tasks")).unwrap();
        fs::create_dir_all(home.join(".config/rhei")).unwrap();
        fs::write(home.join(".config/rhei/settings.json"), "{}").unwrap();
        fs::write(project.join("index.panta.md"), "# Panta: Budget witness\n").unwrap();
        fs::write(project.join("work/index.rhei.md"), "# Rhei: Work\n").unwrap();
        for n in 1..=2 {
            fs::write(
                project.join(format!("work/tasks/{n}.md")),
                format!("### Task {n}: Move {n}\n**State:** queued\n"),
            )
            .unwrap();
        }
        let machine = dir.join("states.yaml");
        fs::write(&machine, "name: journal-ahead\nversion: 1\nstates:\n  queued:\n    initial: true\n    gating: true\n  check:\n    gating: true\n  completed:\n    final: true\ntransitions:\n  - { from: queued, to: check }\n  - { from: check, to: queued }\n  - { from: check, to: completed }\n").unwrap();
        let mut world = Self {
            _dir: dir,
            project,
            home,
            authority,
            machine,
            journal: PathBuf::new(),
            witness: PathBuf::new(),
            old_witness: Vec::new(),
        };
        world.edge("work.1", "queued", "check");
        let uuid = fs::read_dir(world.project.join(".agent-grounds/rhei/budgets"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.join("journal.jsonl").exists())
            .expect("one established account")
            .file_name()
            .unwrap()
            .to_owned();
        world.journal =
            world.project.join(".agent-grounds/rhei/budgets").join(&uuid).join("journal.jsonl");
        world.witness = world.authority.join(uuid).join("history.jsonl");
        world.old_witness = read(&world.witness);
        assert_eq!(
            rows(&world.old_witness).len(),
            3,
            "first legitimate edge establishes three receipts"
        );
        world.edge("work.2", "queued", "check");
        world.prove_valid();
        let journal = read(&world.journal);
        let receipts = rows(&journal);
        assert_eq!(receipts.len(), 5, "second legitimate edge adds identity and transition");
        assert_eq!(receipts[3]["kind"], "identity");
        assert_eq!(receipts[4]["kind"], "transition");
        assert_eq!(receipts[3]["payload"]["display_id"], "work.2");
        assert_eq!(receipts[4]["payload"]["display_id"], "work.2");
        assert!(journal.starts_with(&world.old_witness) && journal.len() > world.old_witness.len());
        assert_eq!(world.old_witness.last(), Some(&b'\n'), "prefix ends at a receipt boundary");
        fs::write(&world.witness, &world.old_witness).unwrap();
        world
    }

    pub fn cli(&self, args: &[&str]) -> Output {
        rhei_command(&self.home)
            .current_dir(&self.project)
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .env("GIT_CEILING_DIRECTORIES", &self.project)
            .env("RHEI_BUDGET_NOW", "2026-12-02T03:34:36Z")
            .arg("--state-machine")
            .arg(&self.machine)
            .args(args)
            .output()
            .unwrap()
    }

    pub fn edge(&self, ticket: &str, from: &str, to: &str) {
        let out = self.cli(&["transition", ".", "--task", ticket, "--from", from, "--to", to]);
        assert!(out.status.success(), "legitimate transition: {}", said(&out));
    }

    pub fn show(&self) -> Output {
        self.cli(&["budget", "show", "."])
    }

    /// Make check runnable only after the legitimate hand transitions. This
    /// avoids a gate-only idle run that never needs to open an account.
    pub fn prepare_run(&self, agent: bool) {
        let script = write_python_agent(&self.project, "side-effect.py",
            "write(pathlib.Path(env('RHEI_ROOT')) / 'spawned', 'unexpected start')\nresult('done')\n");
        let state = if agent {
            let settings = super::budget_support::agent_defaults(&script, "");
            fs::write(self.home.join(".config/rhei/settings.json"), settings).unwrap();
            "    agent: mock\n".to_string()
        } else {
            format!("    program:\n      command: {}\n", fixture_command(&script))
        };
        let machine = fs::read_to_string(&self.machine).unwrap();
        fs::write(
            &self.machine,
            machine.replace(
                "  check:\n    gating: true\n",
                &format!("  check:\n    concurrent: true\n{state}"),
            ),
        )
        .unwrap();
    }

    pub fn damaged(&self) -> Value {
        let out = self.cli(&["budget", "show", ".", "--format", "json"]);
        assert!(!out.status.success(), "damaged inspection refuses: {}", said(&out));
        assert!(out.stdout.is_empty(), "JSON error goes only to stderr");
        let parsed: Value = serde_json::from_slice(&out.stderr).expect("one JSON stderr object");
        parsed["error"].clone()
    }

    pub fn prove_valid(&self) {
        assert_eq!(read(&self.journal), read(&self.witness));
        let out = self.show();
        assert!(
            out.status.success() && stdout(&out).contains("[verified]"),
            "premise: the executable replays the complete journal: {}",
            said(&out)
        );
    }

    /// Add test-only receipts, hashing exact lines, then prove replay through
    /// the real CLI with equal histories before restoring the short witness.
    pub fn append(&self, additions: &[(&str, Value)]) {
        let mut bytes = read(&self.journal);
        let last = rows(&bytes).last().unwrap().clone();
        let start = bytes[..bytes.len() - 1].iter().rposition(|b| *b == b'\n').map_or(0, |n| n + 1);
        let mut hash = format!("sha256:{:x}", Sha256::digest(&bytes[start..bytes.len() - 1]));
        for (i, (kind, payload)) in additions.iter().enumerate() {
            let receipt = json!({"schema": last["schema"], "project_id": last["project_id"],
                "sequence": last["sequence"].as_u64().unwrap()+i as u64+1,
                "receipt_id": format!("receipt:fixture-798-{i}-{}", bytes.len()), "previous_hash": hash,
                "written_at": "2026-12-02T03:34:36Z", "actor": "tester", "kind": kind,
                "window": "2026-12-02", "payload": payload});
            let line = serde_json::to_vec(&receipt).unwrap();
            hash = format!("sha256:{:x}", Sha256::digest(&line));
            bytes.extend(line);
            bytes.push(b'\n');
        }
        fs::write(&self.journal, &bytes).unwrap();
        fs::write(&self.witness, &bytes).unwrap();
        self.prove_valid();
        fs::write(&self.witness, &self.old_witness).unwrap();
    }

    pub fn snapshot(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut paths =
            vec![self.journal.clone(), self.witness.clone(), self.authority.join("roots.json")];
        paths.extend(
            ["index.panta.md", "work/index.rhei.md", "work/tasks/1.md", "work/tasks/2.md"]
                .map(|p| self.project.join(p)),
        );
        paths
            .into_iter()
            .map(|p| {
                let bytes = read(&p);
                (p, bytes)
            })
            .collect()
    }

    pub fn shell(&self, line: &str) -> Output {
        let mut command = rhei_core::platform::system_shell_command(line);
        git_env::scrub_rhei_env(&mut command);
        command.current_dir(&self.project).output().unwrap()
    }

    pub fn kept(&self) -> Vec<PathBuf> {
        fs::read_dir(self.witness.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| {
                p.is_file() && p.extension().is_some_and(|s| s == "jsonl") && p != &self.witness
            })
            .collect()
    }
}
