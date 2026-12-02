//! The executable identity shared by autonomous agents and program states.
//!
//! Unix is the contract's strongest path: the isolated entry must be a symlink,
//! and an executable hostile `rhei` fixture needs no platform-specific launcher.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;

const HOSTILE_VERSION: &str = "rhei 0.5.1-dev (hostile-path-stub)";
const PLAN: &str = r#"# Rhei: Running executable environment

## Tasks

### Task 1: Use Rhei from the worker
**State:** work
"#;

struct HostilePath {
    value: std::ffi::OsString,
    entries: Vec<PathBuf>,
}

fn hostile_path(root: &Path) -> HostilePath {
    let hostile = root.join("old-bin");
    let preserved_a = root.join("preserved-a");
    let preserved_b = root.join("preserved-b");
    fs::create_dir_all(&hostile).expect("hostile PATH directory");
    fs::create_dir_all(&preserved_a).expect("first preserved PATH directory");
    fs::create_dir_all(&preserved_b).expect("second preserved PATH directory");

    let stub = hostile.join("rhei");
    fs::write(
        &stub,
        format!(
            "#!/bin/sh\n\
             if [ \"${{1-}}\" = \"--version\" ]; then\n\
               echo '{HOSTILE_VERSION}'\n\
               exit 0\n\
             fi\n\
             echo \"error: unrecognized subcommand '${{1-}}'\" >&2\n\
             echo \"  tip: a similar subcommand exists: 'roster'\" >&2\n\
             exit 2\n"
        ),
    )
    .expect("hostile rhei stub");
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755))
        .expect("make hostile rhei executable");

    let mut entries = vec![hostile, preserved_a, preserved_b];
    entries.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    let value = std::env::join_paths(&entries).expect("join hostile PATH");
    HostilePath { value, entries }
}

fn expected_version() -> String {
    let output =
        Command::new(rhei_binary()).arg("--version").output().expect("running rhei --version");
    assert!(output.status.success(), "running rhei reports its version");
    stdout(&output).trim().to_string()
}

fn observed_environment(body: &serde_json::Value) -> &serde_json::Value {
    body.get("environment").expect("fixture records its environment")
}

fn assert_running_environment(observed: &serde_json::Value, inherited: &[PathBuf]) {
    let running = fs::canonicalize(rhei_binary()).expect("running rhei resolves");
    let running = running.to_string_lossy();
    let executable = observed["executable"].as_str().unwrap_or("<unset>");
    let resolved = observed["resolved"].as_str().unwrap_or("<not found>");
    let path = observed["path"]
        .as_array()
        .expect("fixture records PATH entries")
        .iter()
        .map(|entry| entry.as_str().expect("PATH entry is text"))
        .collect::<Vec<_>>();
    let inherited = inherited.iter().map(|entry| entry.to_string_lossy()).collect::<Vec<_>>();

    assert_eq!(executable, running, "RHEI_EXECUTABLE_PATH names the running rhei");
    assert_eq!(resolved, running, "bare rhei resolves to that executable");
    assert_eq!(
        path.iter().skip(1).copied().collect::<Vec<_>>(),
        inherited.iter().map(|entry| entry.as_ref()).collect::<Vec<_>>(),
        "the isolated entry is prepended without changing inherited PATH order"
    );
    assert_eq!(
        observed["first_entries"],
        serde_json::json!(["rhei"]),
        "the run-scoped PATH directory contains only rhei"
    );
    assert_eq!(observed["first_rhei_is_symlink"], true, "Unix uses a symlink");
    assert_eq!(
        observed["first_rhei_resolved"].as_str().unwrap_or("<unresolved>"),
        running,
        "the isolated rhei entry points to the running executable"
    );
}

const ENVIRONMENT_EVIDENCE: &str = r#"import json
import shutil

path_entries = os.environ.get('PATH', '').split(os.pathsep)
first = pathlib.Path(path_entries[0])
first_rhei = first / 'rhei'
environment = {
    'executable': os.environ.get('RHEI_EXECUTABLE_PATH'),
    'resolved': str(pathlib.Path(shutil.which('rhei')).resolve()),
    'path': path_entries,
    'first_entries': sorted(entry.name for entry in first.iterdir()),
    'first_rhei_is_symlink': first_rhei.is_symlink(),
    'first_rhei_resolved': str(first_rhei.resolve()),
}
"#;

/// The command is not reconstructed by the fixture: it is the exact backtick
/// command generated under `Leaving a trail`. §FS-rhei-executable-environment
#[test]
fn an_autonomous_agents_prompt_command_uses_the_running_rhei() {
    let dir = unique_temp_dir("running-rhei-agent");
    let inherited = hostile_path(&dir);
    let agent = write_python_agent(
        &dir,
        "agent.py",
        &format!(
            r#"import json
import subprocess

prompt = agent_prompt()
trail = next(line for line in prompt.splitlines() if line.startswith('- You may leave **one** note'))
command = re.search(r'`(rhei note --task [^ ]+ \"<fact>\")`', trail).group(1)
completed = subprocess.run(command, cwd=pathlib.Path.cwd(), shell=True, text=True, capture_output=True)
{ENVIRONMENT_EVIDENCE}
write(pathlib.Path.cwd() / 'agent-evidence.json', json.dumps({{
    'command': command,
    'code': completed.returncode,
    'stdout': completed.stdout,
    'stderr': completed.stderr,
    'environment': environment,
}}, indent=2, sort_keys=True) + '\n')
"#
        ),
    );
    let agent_command =
        serde_json::to_string(&vec![python_command().to_string(), agent.display().to_string()])
            .expect("serialize agent command");
    let settings = dir.join(".agent-grounds/rhei");
    fs::create_dir_all(&settings).expect("settings directory");
    fs::write(
        settings.join("settings.json"),
        format!(
            r#"{{
  "defaults": {{ "agent": "mock", "agent_timeout": "30s" }},
  "agents": {{ "mock": {{ "command": {agent_command}, "stdin_prompt": true }} }}
}}"#
        ),
    )
    .expect("agent settings");
    let plan = write_fixture_file(&dir, "n.rhei.md", PLAN);
    let machine = write_fixture_file(
        &dir,
        "states.yaml",
        r#"name: running-rhei-agent
version: 1
states:
  work:
    initial: true
    agent: mock
  human-review:
    gating: true
  completed:
    final: true
transitions:
  - from: work
    to: human-review
  - from: human-review
    to: completed
"#,
    );

    let output = rhei_command(dir.join(".home"))
        .current_dir(&dir)
        .env("GIT_CEILING_DIRECTORIES", dir.parent().expect("temporary parent"))
        .env("PATH", &inherited.value)
        .arg("--state-machine")
        .arg(&machine)
        .arg("run")
        .arg(&plan)
        .args(["--no-tui", "--no-callbacks"])
        .output()
        .expect("run autonomous agent");
    assert!(
        output.status.success(),
        "agent run failed:\nstdout:\n{}\nstderr:\n{}",
        stdout(&output),
        stderr(&output)
    );
    let evidence: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(dir.join("agent-evidence.json")).expect("agent evidence"),
    )
    .expect("agent evidence JSON");

    assert_eq!(evidence["command"], r#"rhei note --task n.1 "<fact>""#);
    assert!(
        evidence["code"] == 0,
        "the prompt's exact `{}` must reach the running rhei, but {} exited {}:\nstdout:\n{}stderr:\n{}",
        evidence["command"].as_str().unwrap_or("<missing command>"),
        observed_environment(&evidence)["resolved"].as_str().unwrap_or("<unresolved rhei>"),
        evidence["code"],
        evidence["stdout"].as_str().unwrap_or(""),
        evidence["stderr"].as_str().unwrap_or("")
    );
    assert_running_environment(observed_environment(&evidence), &inherited.entries);
}

/// Program states share the executable identity and isolated command lookup
/// with autonomous agents. §FS-rhei-executable-environment
#[test]
fn a_program_states_bare_command_uses_the_running_rhei() {
    let dir = unique_temp_dir("running-rhei-program");
    let inherited = hostile_path(&dir);
    let program = write_python_agent(
        &dir,
        "program.py",
        &format!(
            r#"import json
import subprocess

completed = subprocess.run(['rhei', '--version'], text=True, capture_output=True)
{ENVIRONMENT_EVIDENCE}
write(pathlib.Path.cwd() / 'program-evidence.json', json.dumps({{
    'code': completed.returncode,
    'stdout': completed.stdout,
    'stderr': completed.stderr,
    'environment': environment,
}}, indent=2, sort_keys=True) + '\n')
result('## Result\n\nProgram inspected the running Rhei.\n')
"#
        ),
    );
    let plan = write_fixture_file(&dir, "n.rhei.md", PLAN);
    let machine = write_fixture_file(
        &dir,
        "states.yaml",
        &format!(
            r#"name: running-rhei-program
version: 1
states:
  work:
    initial: true
    program:
      command: {}
  completed:
    final: true
transitions:
  - from: work
    to: completed
    exit_code: 0
"#,
            fixture_command(&program)
        ),
    );

    let output = rhei_command(dir.join(".home"))
        .current_dir(&dir)
        .env("GIT_CEILING_DIRECTORIES", dir.parent().expect("temporary parent"))
        .env("PATH", &inherited.value)
        .arg("--state-machine")
        .arg(&machine)
        .arg("run")
        .arg(&plan)
        .args(["--no-tui", "--no-callbacks"])
        .output()
        .expect("run program state");
    assert!(
        output.status.success(),
        "program run failed:\nstdout:\n{}\nstderr:\n{}",
        stdout(&output),
        stderr(&output)
    );
    let evidence: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(dir.join("program-evidence.json")).expect("program evidence"),
    )
    .expect("program evidence JSON");
    let actual_version = evidence["stdout"].as_str().unwrap_or("").trim();

    assert_eq!(
        actual_version,
        expected_version(),
        "the program state's bare `rhei --version` resolved to {}",
        observed_environment(&evidence)["resolved"].as_str().unwrap_or("<unresolved rhei>")
    );
    assert_eq!(evidence["code"], 0, "running rhei --version succeeds");
    assert_running_environment(observed_environment(&evidence), &inherited.entries);
}
