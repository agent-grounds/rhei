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

fn hostile_path(root: &Path, launcher: Option<&Path>) -> HostilePath {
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

    // An outer run's entry, as when the suite itself runs under rhei: preserved, never taken
    // for this run's (§REQ-test-isolation). After `old-bin`, so the hostile stub still shadows it.
    let outer = root.join("outer/runtime/rhei-executable-0a1b2c");
    fs::create_dir_all(&outer).expect("outer run-scoped PATH directory");
    std::os::unix::fs::symlink(rhei_binary(), outer.join("rhei")).expect("outer rhei symlink");

    let mut entries = launcher.map(Path::to_path_buf).into_iter().collect::<Vec<_>>();
    entries.extend([hostile, outer, preserved_a, preserved_b]);
    entries.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    let value = std::env::join_paths(&entries).expect("join hostile PATH");
    HostilePath { value, entries }
}

/// A stand-in for a pyenv shim: a `python3` that does to `PATH` only what pyenv
/// does - prepends its own directories - and then execs the real interpreter
/// (`sys.executable`) by absolute path, so it never finds itself again. Returns the shim directory,
/// which the caller puts first on the inherited `PATH`, where rhei resolves the
/// worker's bare `python3`. A machine's interpreter launcher is shared state the
/// verdict must not turn on (§REQ-test-isolation), so the test brings its own.
fn path_editing_python3(root: &Path) -> PathBuf {
    let interpreter = python_command();
    // The interpreter itself, never a machine's own shim, so the prefix is only ours.
    let real = Command::new(interpreter)
        .args(["-c", "import sys; print(sys.executable)"])
        .output()
        .expect("locate the real interpreter");
    let real = stdout(&real).trim().to_string();
    assert!(Path::new(&real).is_file(), "`{interpreter}` names its executable: {real:?}");
    let launcher = root.join("launcher");
    let shims = launcher.join("shims");
    let prepended = [launcher.join("versions/stand-in/bin"), launcher.join("libexec")];
    for dir in prepended.iter().chain([&shims]) {
        fs::create_dir_all(dir).expect("launcher directory");
    }
    let prefix = std::env::join_paths(&prepended).expect("join launcher prefix");
    let shim = shims.join(interpreter);
    fs::write(
        &shim,
        format!(
            "#!/bin/sh\nPATH={}:\"$PATH\" exec {} \"$@\"\n",
            rhei_core::platform::shell_quote(&prefix.to_string_lossy()),
            rhei_core::platform::shell_quote(&real),
        ),
    )
    .expect("launcher shim");
    fs::set_permissions(&shim, fs::Permissions::from_mode(0o755))
        .expect("make launcher shim executable");
    shims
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

/// What the worker's interpreter launcher puts ahead of the `PATH` it is given,
/// measured by spawning the same bare interpreter outside rhei, from the same
/// directory and `HOME`, with the inherited `PATH`. Empty for a plain
/// interpreter; a pyenv shim's own directories otherwise. The launcher is the
/// machine's, so the verdict subtracts it rather than pinning it
/// (§REQ-test-isolation).
fn launcher_prefix(dir: &Path, inherited: &HostilePath) -> Vec<String> {
    let output = Command::new(python_command())
        .current_dir(dir)
        .env("HOME", dir.join(".home"))
        .env("PATH", &inherited.value)
        .args(["-c", "import os; print(os.environ.get('PATH', ''))"])
        .output()
        .expect("spawn the worker's interpreter outside rhei");
    assert!(output.status.success(), "the control interpreter runs:\n{}", stderr(&output));
    let observed = std::env::split_paths(stdout(&output).trim_end_matches(['\r', '\n']))
        .map(|entry| entry.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let inherited = inherited.entries.iter().map(|e| e.to_string_lossy()).collect::<Vec<_>>();
    let split = observed.len().checked_sub(inherited.len());
    assert!(
        split.is_some_and(|split| observed[split..] == inherited[..]),
        "the interpreter launcher keeps the PATH it is given as its tail\n  launcher: {observed:?}\n  given: {inherited:?}"
    );
    observed[..split.unwrap_or_default()].to_vec()
}

fn assert_running_environment(
    observed: &serde_json::Value,
    inherited: &[PathBuf],
    launcher_prefix: &[String],
) {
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
    // Rhei's entry is found by name, not position: a launcher's prefix sits ahead of it.
    let rhei_entries = observed["rhei_entries"].as_array().expect("fixture records rhei's entries");
    assert_eq!(rhei_entries.len(), 1, "exactly one run-scoped rhei entry on PATH: {path:?}");
    let rhei_entry = rhei_entries[0].as_str().expect("rhei's entry is text");
    let at = path.iter().position(|entry| *entry == rhei_entry).expect("rhei's entry is on PATH");
    assert_eq!(
        &path[..at],
        launcher_prefix,
        "only the interpreter launcher's own prefix, as measured outside rhei, precedes the isolated entry"
    );
    assert_eq!(
        path[at + 1..].to_vec(),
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
# This run's entry only: an outer run's `runtime/rhei-executable-*` may be inherited.
run_runtime = (pathlib.Path.cwd() / 'runtime').resolve()
rhei_entries = [entry for entry in path_entries
                if pathlib.Path(entry).name.startswith('rhei-executable-')
                and pathlib.Path(entry).parent.resolve() == run_runtime]
first = pathlib.Path(rhei_entries[0]) if len(rhei_entries) == 1 else None
first_rhei = first / 'rhei' if first else None
environment = {
    'executable': os.environ.get('RHEI_EXECUTABLE_PATH'),
    'resolved': str(pathlib.Path(shutil.which('rhei')).resolve()),
    'path': path_entries,
    'rhei_entries': rhei_entries,
    'first_entries': sorted(entry.name for entry in first.iterdir()) if first else None,
    'first_rhei_is_symlink': first_rhei.is_symlink() if first_rhei else None,
    'first_rhei_resolved': str(first_rhei.resolve()) if first_rhei else None,
}
"#;

/// The command is not reconstructed by the fixture: it is the exact backtick
/// command generated under `Leaving a trail`. §FS-rhei-executable-environment
#[test]
fn an_autonomous_agents_prompt_command_uses_the_running_rhei() {
    assert_agent_uses_the_running_rhei("running-rhei-agent", false);
}

/// The same contract when the worker's `python3` is a launcher that prepends its
/// own `PATH` entries before the interpreter starts, as a pyenv shim does: what
/// rhei handed over is still pinned exactly, and what the launcher added is not
/// read as rhei's. §FS-rhei-executable-environment
#[test]
fn an_autonomous_agents_prompt_command_uses_the_running_rhei_behind_a_path_editing_python3() {
    assert_agent_uses_the_running_rhei("running-rhei-agent-launcher", true);
}

fn assert_agent_uses_the_running_rhei(label: &str, path_editing_launcher: bool) {
    let dir = unique_temp_dir(label);
    let launcher = path_editing_launcher.then(|| path_editing_python3(&dir));
    let inherited = hostile_path(&dir, launcher.as_deref());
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
    let prefix = launcher_prefix(&dir, &inherited);
    assert_running_environment(observed_environment(&evidence), &inherited.entries, &prefix);
}

/// Program states share the executable identity and isolated command lookup
/// with autonomous agents. §FS-rhei-executable-environment
#[test]
fn a_program_states_bare_command_uses_the_running_rhei() {
    assert_program_uses_the_running_rhei("running-rhei-program", false);
}

/// A program state run by a `PATH`-editing `python3` launcher, as a pyenv shim
/// is: rhei's run-scoped entry and the inherited order are still pinned, and
/// the launcher's own prefix is not. §FS-rhei-executable-environment
#[test]
fn a_program_states_bare_command_uses_the_running_rhei_behind_a_path_editing_python3() {
    assert_program_uses_the_running_rhei("running-rhei-program-launcher", true);
}

fn assert_program_uses_the_running_rhei(label: &str, path_editing_launcher: bool) {
    let dir = unique_temp_dir(label);
    let launcher = path_editing_launcher.then(|| path_editing_python3(&dir));
    let inherited = hostile_path(&dir, launcher.as_deref());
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
    let prefix = launcher_prefix(&dir, &inherited);
    assert_running_environment(observed_environment(&evidence), &inherited.entries, &prefix);
}
