// `rhei schedule`: a plan's whole schedule, projected read-only under a fixed
// and written outcome policy. The plan is read the way `rhei run` reads it, the
// walk beside this file takes every scheduling decision through the run's own
// functions, and nothing is started, locked or written.

// §FS-rhei-schedule §AR-agent-orchestrator-workflow.3.3.3 §AR-source-file-size.3

// `rhei schedule`'s flags, beside the command that reads them: the declaration
// file is at its size bound. §FS-rhei-schedule.1
#[derive(Args, Debug)]
struct ScheduleOptions {
    #[arg(long, value_name = "PATH", help = STATE_MACHINE_HELP, add = ArgValueCompleter::new(complete_yaml_path))]
    state_machine: Option<PathBuf>,
    /// Path to the markdown plan file (.rhei.md); omitted, the nearest
    /// enclosing project, workspace, or lone plan is used
    #[arg(value_name = "RHEI_PLAN", add = ArgValueCompleter::new(complete_rhei_plan_path))]
    input: Option<PathBuf>,
    /// Narrow to the named rhei (repeatable; one id per flag). A rhei id
    /// is its file stem or directory name; default is the whole project
    #[arg(long = "rhei", value_name = "RHEI_ID", add = ArgValueCompleter::new(complete_rhei_id))]
    rhei: Vec<String>,
    /// Project the admissions `rhei run --parallel N` would make (0 = unlimited)
    #[arg(long, default_value_t = 1, add = ArgValueCompleter::new(complete_parallel))]
    parallel: usize,
}

/// The policy header, in the words §FS-rhei-schedule.2 gives it. §FS-rhei-schedule.1
const SCHEDULE_POLICY: &str = "\
Assumed policy: supervisors release without steering; an agent's ticket takes
the edge the engine selects on a clean exit; agents and programs leave their
declared outputs and results; programs exit 0; callbacks succeed without
effects; polls succeed on the first attempt; a gate ends the projection.
Completion order is assumed.";

/// Project `input`'s schedule and print it. Exit 0 when the projection is
/// complete or ends at a gate; an error otherwise. §FS-rhei-schedule.4
fn schedule_command(
    input: &Path,
    state_machine_path: Option<&Path>,
    opts: RunOptions,
) -> MietteResult<()> {
    let input_buf = run_artifact_root(input);
    let input = input_buf.as_path();
    // The run's own reading, with none of its setup: no lock, no run identity,
    // no evidence, no price book written. §FS-rhei-schedule.5
    let mut loaded = load_plan_for_run(input, &opts, state_machine_path)?;
    let workspace_root = run_execution_root(input);
    let scope = resolve_rhei_scope(&loaded, opts.rhei_scope())?;
    let resolved = resolve_state_machines_for_loaded_plan(input, &loaded, state_machine_path)?;
    let machines = ExecutionMachines::build(&resolved, input, &loaded)?
        .with_state_machine_override(state_machine_path);
    let settings = load_merged_settings(&workspace_root)?;
    // §FS-rhei-schedule.4: an invalid plan fails as `rhei validate` would.
    let mut report = rhei_validator::validate_with_machine_set(&loaded.rhei, &machines.set);
    report
        .errors
        .extend(validate_plan_settings_references(&loaded.rhei, &machines.set, &settings));
    if report.has_errors() {
        return Err(validation_report(
            input,
            &resolved.validation_sources(&loaded.rhei_ids),
            &report.errors,
            &report.help,
        ));
    }
    // §FS-rhei-schedule.3: the run's fallback when every ticket shares one file.
    let LayoutParallel { parallel, warning: layout_warning, .. } =
        parallel_for_layout(input, &loaded, opts.parallel());
    if let Some(warning) = layout_warning {
        eprintln!("warning: {warning}");
    }
    let scene = ScheduleScene {
        input,
        runtime_dir: workspace_root.join("runtime"),
        workspace_root,
        machines,
        settings,
        opts,
        scope,
        max_parallel: parallel,
    };
    let mut projection = Projection::default();
    // §FS-rhei-schedule.1: a refusal names what `rhei schedule` reads, not a run's flags.
    let end = projection.walk(&scene, &mut loaded).map_err(|err| match err.downcast_ref::<NoAgentConfigured>() {
        Some(refusal) => refusal.for_schedule(),
        None => err,
    })?;
    print!("{}", render_schedule(&projection, &end));
    if end.succeeded() {
        return Ok(());
    }
    Err(miette!(
        help = "every line above is assumed (see `rhei schedule --help`); fix the plan, or run it to see what really happens",
        "the schedule projection stopped before the plan's end: {}",
        end.describe()
    ))
}

/// The projection as text: the policy header, admissions and steps in the
/// order they happened, the closing line, and a stall's explanation.
/// §FS-rhei-schedule.1
fn render_schedule(projection: &Projection, end: &ScheduleEnd) -> String {
    let mut out = format!("{SCHEDULE_POLICY}\n");
    for line in &projection.lines {
        match line {
            ProjectedLine::Batch(batch) => out.push_str(&format!(
                "batch {} (assumed): ready {}; admitted {}\n",
                batch.number,
                batch.ready.join(", "),
                batch.admitted.join(", ")
            )),
            ProjectedLine::Step(index) => {
                out.push_str(&format!("{}\n", render_step(*index + 1, &projection.steps[*index])))
            }
        }
    }
    let mut closing = format!("(assumed) {} invocations; {}", projection.steps.len(), end.describe());
    // §FS-rhei-schedule.2: the supervisor visits whose steering is not modelled.
    if projection.supervisor_visits > 0 {
        closing.push_str(&format!(
            "; {} supervisor visits assumed to append and cancel nothing",
            projection.supervisor_visits
        ));
    }
    out.push_str(&format!("{closing}\n"));
    // §FS-rhei-schedule.4.1: in the words the dry run and the run report use.
    if let ScheduleEnd::Stall(lines) = end {
        if !lines.is_empty() {
            out.push_str("Why each remaining ticket is not moving:\n");
            for line in lines {
                out.push_str(&format!("  {line}\n"));
            }
        }
    }
    out
}

/// `<n> (assumed) <kind> <worker> <task-id> <state> visit <v> -> <outcome>[; <notes>]`.
/// §FS-rhei-schedule.1
fn render_step(number: usize, step: &ProjectedStep) -> String {
    let outcome = step.outcome.as_deref().unwrap_or("(unsettled)");
    let mut line = format!(
        "{number} (assumed) {} {} {} {} visit {} -> {outcome}",
        step.kind.label(),
        step.worker,
        step.task,
        step.state,
        step.visit
    );
    for note in &step.notes {
        line.push_str(&format!("; {note}"));
    }
    line
}
