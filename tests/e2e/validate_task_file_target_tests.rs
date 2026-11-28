//! Explicit task-file validation must refuse the input with a usable workspace
//! correction, in either layout from #782. §FS-rhei-validate.1.2

use super::*;

struct Fixture {
    root: TestDir,
    home: PathBuf,
    workspace: PathBuf,
}

fn fixture(project_member: bool) -> Fixture {
    let root = unique_temp_dir("validate-task-file-782");
    let container = root.join("project space");
    let workspace = container.join("csa-selective");
    fs::create_dir_all(workspace.join("tasks/deep slices")).unwrap();
    fs::write(workspace.join("index.rhei.md"), "# Rhei: Selective slices\n").unwrap();
    // Reconstruct the report's five-file dependency chain, then extend it with
    // a recursively discovered task whose path contains spaces.
    let mut prior = None;
    for (file, id) in [
        ("01-workspace.md", "workspace"),
        ("02-survey.md", "survey"),
        ("03-agora.md", "agora"),
        ("04-roadmap.md", "roadmap"),
        ("05-deliver.md", "deliver"),
        ("deep slices/06-review.md", "review"),
    ] {
        let dependency = prior.map(|id| format!("**Prior:** Task {id}\n")).unwrap_or_default();
        fs::write(
            workspace.join("tasks").join(file),
            format!("### Task {id}: {id}\n\n**State:** pending\n{dependency}\nDo {id}.\n"),
        )
        .unwrap();
        prior = Some(id);
    }
    // These are supported Single-File Plans, not discovered workspace tasks:
    // one outside tasks/ and one under a hidden directory.
    for file in ["docs/control.rhei.md", "tasks/.hidden/control.rhei.md"] {
        let path = workspace.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            path,
            "# Rhei: Control\n\n## Tasks\n\n### Task control: Control\n**State:** completed\n",
        )
        .unwrap();
    }
    if project_member {
        fs::write(container.join("index.panta.md"), "# Panta: Selective project\n").unwrap();
    }
    let home = root.join("home");
    Fixture { root, home, workspace }
}

fn validate(fixture: &Fixture, cwd: &Path, input: &Path) -> CliRun {
    let output = rhei_command(&fixture.home)
        .current_dir(cwd)
        .arg("validate")
        .arg(input)
        .output()
        .expect("validate must execute");
    let result = CliRun::from(&output);
    println!(
        "$ (cd {} && rhei validate {})\n{}{}[exit {:?}]",
        cwd.display(),
        input.display(),
        result.stdout,
        result.stderr,
        result.status.code()
    );
    result
}

/// Check the printed command against the actual manifest before executing it
/// through the platform shell. This catches wrong bases and broken quoting,
/// without requiring a particular choice of relative versus absolute paths.
fn check_correction(
    fixture: &Fixture,
    cwd: &Path,
    diagnostic: &str,
    machine: Option<&Path>,
) -> Result<(), String> {
    let correction = diagnostic
        .lines()
        .find_map(|line| line.find("rhei validate ").map(|start| line[start..].trim()))
        .ok_or("no single-line runnable rhei validate correction")?;
    let manifest = fixture.workspace.join("index.rhei.md");
    let relative = if cwd == fixture.workspace {
        PathBuf::from("index.rhei.md")
    } else if cwd == &*fixture.root {
        PathBuf::from("project space/csa-selective/index.rhei.md")
    } else if cwd == fixture.workspace.join("tasks") {
        PathBuf::from("../index.rhei.md")
    } else {
        PathBuf::from("../../index.rhei.md")
    };
    // The refusal may print the canonical manifest, which differs from the
    // fixture path where temp dirs are symlinked (macOS) or short-named (Windows).
    let canonical = rhei_core::platform::canonical_path(&manifest).unwrap();
    let candidates = [manifest, canonical, relative.clone(), Path::new(".").join(relative)];
    let machine_argument = machine
        .map(|path| format!(" --state-machine {}", shell_quote(&path.to_string_lossy())))
        .unwrap_or_default();
    if !candidates.iter().any(|path| {
        correction
            == format!("rhei validate {}{machine_argument}", shell_quote(&path.to_string_lossy()))
    }) {
        return Err(format!("correction must target the owning index from this cwd: {correction}"));
    }
    let line = format!(
        "{} {}",
        shell_quote(&rhei_binary().to_string_lossy()),
        correction.strip_prefix("rhei ").unwrap()
    );
    let mut command = rhei_core::platform::system_shell_command(&line);
    // Use the harness's isolated home and scrubbed environment for the shell
    // as well as for direct CLI invocations.
    let environment = rhei_command(&fixture.home);
    for (name, value) in environment.get_envs() {
        if let Some(value) = value {
            command.env(name, value);
        } else {
            command.env_remove(name);
        }
    }
    let output = command.current_dir(cwd).output().expect("correction must execute");
    let result = CliRun::from(&output);
    if !result.status.success() || !result.stdout.contains("Validation succeeded") {
        return Err(format!("printed correction failed: {}{}", result.stdout, result.stderr));
    }
    Ok(())
}

fn check_refusal(
    fixture: &Fixture,
    cwd: &Path,
    input: &Path,
    result: &CliRun,
    machine: Option<&Path>,
) -> Vec<String> {
    let mut failures = Vec::new();
    let diagnostic = &result.stderr;
    let lower = diagnostic.to_ascii_lowercase();
    for (holds, requirement) in [
        (!result.status.success(), "must refuse the task-file target"),
        (
            diagnostic.contains(input.file_name().unwrap().to_str().unwrap()),
            "must name the task file",
        ),
        (lower.contains("task file"), "must classify the input as a task file"),
        (
            diagnostic.contains("Directory Workspace"),
            "must identify the owning Directory Workspace",
        ),
        (diagnostic.contains("index.rhei.md"), "must name the owning manifest"),
    ] {
        if !holds {
            failures.push(requirement.to_owned());
        }
    }
    for misleading in [
        "cannot access ''",
        "no such file or directory",
        "os error 2",
        "nothing exists at that path",
        "check the spelling",
        "parse error",
        "## tasks",
        "# rhei:",
    ] {
        if lower.contains(misleading) {
            failures.push(format!("must not misdiagnose the valid task file with {misleading:?}"));
        }
    }
    if let Err(error) = check_correction(fixture, cwd, diagnostic, machine) {
        failures.push(error);
    }
    failures
}

fn exercise(project_member: bool) {
    let fixture = fixture(project_member);
    // Premises run before the red assertions: the complete workspace is valid
    // through both accepted targets, including normal Panta project scope.
    for target in ["index.rhei.md", "."] {
        let control = validate(&fixture, &fixture.workspace, Path::new(target));
        assert_success(&control);
        assert_eq!(control.stdout.contains("Scope:"), project_member);
    }
    for target in ["docs/control.rhei.md", "tasks/.hidden/control.rhei.md"] {
        assert_success(&validate(&fixture, &fixture.workspace, &fixture.workspace.join(target)));
    }
    let nested = Path::new("tasks/deep slices/06-review.md");
    let cases = [
        (fixture.workspace.clone(), PathBuf::from("tasks/05-deliver.md")),
        (fixture.workspace.clone(), PathBuf::from("./tasks/05-deliver.md")),
        (fixture.workspace.clone(), fixture.workspace.join("tasks/05-deliver.md")),
        (fixture.workspace.clone(), nested.to_path_buf()),
        (fixture.workspace.clone(), Path::new(".").join(nested)),
        (fixture.workspace.clone(), fixture.workspace.join(nested)),
        (fixture.root.to_path_buf(), Path::new("project space/csa-selective").join(nested)),
        (fixture.workspace.join("tasks"), PathBuf::from("05-deliver.md")),
        (fixture.workspace.join("tasks/deep slices"), PathBuf::from("06-review.md")),
    ];
    let mut failures = Vec::new();
    for (cwd, input) in cases {
        let before = fs::read(cwd.join(&input)).unwrap();
        let result = validate(&fixture, &cwd, &input);
        assert_eq!(fs::read(cwd.join(&input)).unwrap(), before, "validate must be read-only");
        let problems = check_refusal(&fixture, &cwd, &input, &result, None);
        if !problems.is_empty() {
            failures.push(format!(
                "{} from {}: {}",
                input.display(),
                cwd.display(),
                problems.join("; ")
            ));
        }
    }
    assert!(failures.is_empty(), "task-file refusal contract failed:\n{}", failures.join("\n"));
}

// §FS-rhei-validate.1.2
#[test]
fn validate_task_file_target_standalone() {
    exercise(false);
}

// §FS-rhei-validate.1.2
#[test]
fn validate_task_file_target_project_member() {
    exercise(true);
}

/// The workspace needs this override, so executing the printed correction
/// proves propagation as well as quoting and invocation-relative resolution.
/// §FS-rhei-validate.1.2 §FS-rhei-errors.1.2.1
#[test]
fn validate_task_file_target_retains_explicit_state_machine() {
    for project_member in [false, true] {
        let fixture = fixture(project_member);
        let task = fixture.workspace.join("tasks/05-deliver.md");
        let raw = fs::read_to_string(&task)
            .unwrap()
            .replace("**State:** pending", "**State:** review_waiting");
        fs::write(&task, &raw).unwrap();
        fs::write(
            fixture.workspace.parent().unwrap().join("custom machine's.yaml"),
            "name: custom\nversion: 1\nstates:\n  pending:\n    initial: true\n  review_waiting: {}\n  completed:\n    final: true\ntransitions:\n  - { from: pending, to: review_waiting }\n  - { from: review_waiting, to: completed }\n",
        )
        .unwrap();
        // The default-machine control must fail on the custom state; otherwise
        // a pasted command could accidentally pass after losing the override.
        let without = validate(&fixture, &fixture.workspace, Path::new("index.rhei.md"));
        assert!(!without.status.success(), "the fixture must require the override");
        assert!(without.stderr.contains("review_waiting"), "{}", without.stderr);
        for (cwd, input, index, machine) in [
            (
                fixture.workspace.clone(),
                "tasks/05-deliver.md",
                "index.rhei.md",
                "../custom machine's.yaml",
            ),
            (
                fixture.workspace.join("tasks"),
                "05-deliver.md",
                "../index.rhei.md",
                "../../custom machine's.yaml",
            ),
        ] {
            let premise = rhei_command(&fixture.home)
                .current_dir(&cwd)
                .args(["validate", index, "--state-machine", machine])
                .output()
                .unwrap();
            assert_success(&CliRun::from(&premise));
            for before_subcommand in [false, true] {
                let mut command = rhei_command(&fixture.home);
                command.current_dir(&cwd);
                if before_subcommand {
                    command.args(["--state-machine", machine, "validate", input]);
                } else {
                    command.args(["validate", input, "--state-machine", machine]);
                }
                let output = command.output().unwrap();
                let result = CliRun::from(&output);
                let failures = check_refusal(
                    &fixture,
                    &cwd,
                    Path::new(input),
                    &result,
                    Some(Path::new(machine)),
                );
                assert!(
                    failures.is_empty(),
                    "{before_subcommand}: {failures:?}\n{}",
                    result.stderr
                );
                assert_eq!(fs::read_to_string(&task).unwrap(), raw, "validation is read-only");
            }
        }
    }
}
