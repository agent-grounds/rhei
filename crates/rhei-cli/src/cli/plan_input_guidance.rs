// Diagnostics for plan paths whose filesystem shape is real but not a Rhei
// input. Kept separate from generic filesystem guidance because a missing
// manifest is an authoring-shape failure, not an I/O failure.

/// Refuse explicitly addressed workspace task files before standalone parsing
/// diagnostics or root access can misdiagnose them. Discovery owns membership,
/// including recursive and hidden-path rules, but a directly addressed complete
/// Single-File Plan keeps its plan role. §FS-rhei-validate.1.2
fn refuse_workspace_task_file_target(path: &Path) -> MietteResult<()> {
    if !path.is_file() || !matches!(plan_input_shape(path), PlanShape::File) {
        return Ok(());
    }
    let resolved = rhei_core::platform::canonical_path(path)
        .map_err(|err| file_io_report(path, "failed to resolve validation target", err))?;
    // §FS-rhei-panta.6.8: no workspace at or above a ceiling claims the file.
    for directory in rhei_core::ceiling::walk_up(&resolved).skip(1) {
        let tasks = directory.join("tasks");
        if !resolved.starts_with(&tasks) || !workspace::is_workspace(directory) {
            continue;
        }
        // Preserve complete plans before unrelated discovery can fail; the parser
        // owns fence, frontmatter and BOM semantics. §FS-rhei-validate.1.2.1
        if rhei_core::parser::parse(&read_input_file(path)?).is_ok() {
            return Ok(());
        }
        let files = workspace::discover_task_files(&tasks)
            .map_err(|err| nested_parse_report(&err))?;
        if files.contains(&resolved) {
            let manifest = directory.join(workspace::RHEI_INDEX_FILE);
            return Err(miette!(
                help = format!(
                    "validate the workspace instead: {}",
                    help_command_for_target("validate", &manifest)
                ),
                "'{}' is a task file of the Directory Workspace at '{}', whose manifest is '{}'",
                path.display(),
                directory.display(),
                manifest.display()
            ));
        }
    }
    Ok(())
}

/// Diagnose a directory that has neither plan manifest, with a direct
/// correction when `rhei run DIRECTORY --rhei ID` named its child workspace.
/// §FS-rhei-errors.3.2
fn unrecognized_plan_directory_report(
    path: &Path,
    run: Option<RunPlanInput<'_>>,
) -> MietteResult<Report> {
    for manifest in [workspace::PANTA_INDEX_FILE, workspace::RHEI_INDEX_FILE] {
        let manifest = path.join(manifest);
        match fs::metadata(&manifest) {
            Ok(_) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(file_io_report(&manifest, "failed to inspect plan manifest", err));
            }
        }
    }

    let shape_help = format!(
        "add `{}` to make this directory a Panta Project, or add `{}` instead to make it a \
         Directory Workspace. Otherwise, pass the actual plan or workspace path.",
        workspace::PANTA_INDEX_FILE,
        workspace::RHEI_INDEX_FILE
    );
    let help = run
        .and_then(|run| {
            (run.options.rhei_scope().len() == 1)
                .then(|| (run, run.options.rhei_scope()[0].trim()))
        })
        .filter(|(_, id)| !id.is_empty())
        .and_then(|(run, id)| {
            let child = path.join(id);
            let is_selected_workspace = workspace::is_workspace(&child)
                && workspace::rhei_id_for_path(&child).is_ok_and(|child_id| child_id == id);
            is_selected_workspace.then(|| {
                let command = corrected_run_command(&child, run);
                format!(
                    "{shape_help} As invoked, '{}' is one level above the selected Directory \
                     Workspace '{}'. Run that workspace directly with: {command}",
                    path.display(),
                    child.display()
                )
            })
        })
        .unwrap_or(shape_help);

    Ok(miette!(
        help = help,
        "'{}' is not a recognized Panta Project or Directory Workspace",
        path.display()
    ))
}

/// What a plan path is by its shape: the one question the plan loaders, `rhei roster`
/// and `rhei budget` ask alike, each answering it its own way. It reads no plan and
/// judges no name. §FS-rhei-errors.3.2 §FS-rhei-panta.6
enum PlanShape {
    Project(PathBuf),
    Workspace(PathBuf),
    /// A directory holding neither manifest.
    UnrecognizedDir,
    /// Anything else, which is a file only if the caller finds one there.
    File,
}

fn plan_input_shape(path: &Path) -> PlanShape {
    if let Some(project) = workspace::panta_project_dir(path) {
        PlanShape::Project(project)
    } else if let Some(directory) = workspace::workspace_dir(path) {
        PlanShape::Workspace(directory)
    } else if path.is_dir() {
        PlanShape::UnrecognizedDir
    } else {
        PlanShape::File
    }
}

#[derive(Clone, Copy)]
struct RunPlanInput<'a> {
    options: &'a RunOptions,
    state_machine: Option<&'a Path>,
}

/// Rebuild a parsed run invocation with only its plan path corrected.
/// Every emitted word is quoted by `shell_command`. §FS-rhei-errors.1.2
fn corrected_run_command(path: &Path, run: RunPlanInput<'_>) -> String {
    let standalone = &run.options.standalone;
    let agent = &run.options.agent;
    let program = &run.options.program;
    let snapshot = &run.options.snapshot;
    let mut arguments = vec!["rhei".to_string(), "run".to_string(), path.display().to_string()];

    push_path_option(&mut arguments, "--state-machine", run.state_machine);
    push_flag(&mut arguments, "--dry-run", standalone.dry_run);
    push_flag(&mut arguments, "--no-callbacks", standalone.no_callbacks);
    push_flag(&mut arguments, "--continue-on-error", standalone.continue_on_error);
    if standalone.parallel != 1 {
        push_option(&mut arguments, "--parallel", standalone.parallel.to_string());
    }
    push_path_option(&mut arguments, "--prices", standalone.prices.as_deref());
    for rhei in &standalone.rhei {
        push_option(&mut arguments, "--rhei", rhei.clone());
    }
    push_flag(&mut arguments, "--tui", standalone.tui);
    push_flag(&mut arguments, "--no-tui", standalone.no_tui);
    push_flag(
        &mut arguments,
        "--json",
        standalone.json || headless_launcher_flag_was_supplied("--json"),
    );
    push_flag(
        &mut arguments,
        "--json-agent-output",
        standalone.json_agent_output
            || headless_launcher_flag_was_supplied("--json-agent-output"),
    );
    push_flag(
        &mut arguments,
        "--headless",
        standalone.headless || headless_launcher_flag_was_supplied("--headless"),
    );
    push_flag(&mut arguments, "--dashboard", standalone.dashboard);
    push_flag(&mut arguments, "--no-dashboard", standalone.no_dashboard);

    push_flag(&mut arguments, "--no-agent", agent.no_agent);
    push_string_option(&mut arguments, "--agent", agent.agent.as_deref());
    push_string_option(&mut arguments, "--agent-mode", agent.agent_mode.as_deref());
    push_string_option(&mut arguments, "--model", agent.model.as_deref());
    push_flag(&mut arguments, "--no-program", program.no_program);
    push_string_option(&mut arguments, "--program-timeout", program.program_timeout.as_deref());
    push_string_option(&mut arguments, "--from-snapshot", snapshot.from_snapshot.as_deref());
    push_flag(&mut arguments, "--override-inherit", snapshot.override_inherit);
    push_string_option(&mut arguments, "--task", snapshot.snapshot_task.as_deref());
    push_string_option(&mut arguments, "--target", snapshot.snapshot_target.as_deref());

    shell_command(arguments)
}

fn push_flag(arguments: &mut Vec<String>, flag: &str, enabled: bool) {
    if enabled {
        arguments.push(flag.to_string());
    }
}

fn push_option(arguments: &mut Vec<String>, flag: &str, value: String) {
    // Keep leading hyphens in a value from becoming CLI options on paste. §FS-rhei-errors.1.2
    if value.starts_with('-') {
        arguments.push(format!("{flag}={value}"));
    } else {
        arguments.push(flag.to_string());
        arguments.push(value);
    }
}

fn push_string_option(arguments: &mut Vec<String>, flag: &str, value: Option<&str>) {
    if let Some(value) = value {
        push_option(arguments, flag, value.to_string());
    }
}

fn push_path_option(arguments: &mut Vec<String>, flag: &str, value: Option<&Path>) {
    if let Some(value) = value {
        push_option(arguments, flag, value.display().to_string());
    }
}
