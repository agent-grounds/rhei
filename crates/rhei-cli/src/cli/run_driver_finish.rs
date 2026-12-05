// How a `rhei run` ends, in either execution mode: the stopping decision, the
// summary lines, and the halt error.
//
// Its own part because the ending reads only what the pass loop left behind —
// the tally and the plan on disk — and is the same for both modes but for the
// constants a mode names.

// §AR-agent-orchestrator-workflow.3.3.2 §AR-source-file-size.3 §FS-rhei-run-report.3.1

/// The run's own account of how it ended, read once and rendered on every
/// surface: the console, `run_finished`, and the durable report.
struct RunEnding {
    /// Read once: a signal arriving later — while the TUI is parked on its
    /// finished screen — did not cut the loop short. §FS-rhei-run.3.2
    interrupted: bool,
    terminal_count: usize,
    total_tasks: usize,
    /// One payload for every outcome a selected run can reach.
    /// §FS-rhei-run-json.2.1
    stop: Option<rhei_tui::RunStop>,
    /// §FS-rhei-cost-accounting.7: `RunFinished` carries available run totals.
    accounting: Option<RunAccountingRollup>,
}

/// Decide how the run stopped and print the summary that says so; a dry run
/// that cannot predict success returns its error here. §FS-rhei-run.3
/// §FS-rhei-run.4 §FS-rhei-run-report.3.1
fn conclude_run<M: RunMode>(
    mode: &M,
    scene: &RunScene<'_>,
    tally: &RunTally,
    live: &LiveRunContext,
) -> MietteResult<RunEnding> {
    let (input, opts) = (scene.input, scene.opts);
    let interrupted = interrupted_by_signal();
    // Say plainly that the run stopped, so the summary below is not read as a
    // finished run. §FS-rhei-run.3.2
    if interrupted && M::WARNS_ON_INTERRUPT {
        scene.warn(
            "\nRun interrupted: no further work was scheduled, and interrupted \
             invocations left their tickets in the state they were worked in.",
        );
    }

    // The stopping decision, read once against the plan as the loop left it.
    // §FS-rhei-run.4: a preview predicts it only when its own scan found
    // nothing schedulable, which is `pass` never leaving zero.
    let stopped = opts.until_idle().then(|| load_run_plan(input)).transpose()?;
    let machines = &live.machines.set;
    let idle = stopped
        .as_ref()
        .filter(|_| !interrupted && (!opts.dry_run() || tally.pass == 0))
        .and_then(|loaded| {
            // Judged where the last ready scan stood, which a poll it held is
            // still pending to. §FS-rhei-run.5.1
            let spawns = scene.spawns(loaded, live).judged_at(tally.last_read_at);
            idle_return(&loaded.rhei, machines, &live.settings, &scene.rhei_scope, &spawns)
        });
    if idle.is_some() {
        request_idle_exit();
    }
    let idle_stop = idle.as_ref().zip(stopped.as_ref());

    let (terminal_count, total_tasks) = if opts.dry_run() {
        // §FS-rhei-run-report.3.5: one closing phrase, whichever mode ran.
        scene.info("\nDry run complete - no agents were spawned.");
        if let Some((idle, loaded)) = idle_stop {
            let terminal = terminal_task_count(&loaded.rhei, machines);
            scene.info(idle_console_line(idle, terminal, total_task_count(&loaded.rhei)));
        }
        if !tally.manual_only_dry_run.is_empty() {
            return Err(manual_only_dry_run_error(&tally.manual_only_dry_run));
        }
        if let Some(refusal) = mode.dry_run_refusal() {
            return Err(refusal);
        }
        // The real run halts here; so must the prediction of it. §FS-rhei-run.4
        if tally.halted_needs_human {
            return Err(dry_run_halt_error());
        }
        (0usize, 0usize)
    } else if let Some((idle, loaded)) = idle_stop {
        // Idle is its own outcome, so it replaces the `Run complete:` line
        // rather than qualifying it. §FS-rhei-run-report.3.1
        let terminal_count = terminal_task_count(&loaded.rhei, machines);
        let total_tasks = total_task_count(&loaded.rhei);
        scene.info(idle_console_line(idle, terminal_count, total_tasks));
        for line in final_state_lines(&loaded.rhei) {
            scene.info(line);
        }
        (terminal_count, total_tasks)
    } else {
        let loaded = load_run_plan(input)?;
        let spawned_nothing = tally.agents_spawned == 0 && tally.programs_spawned == 0;
        if spawned_nothing && tally.callback_transitions == 0 {
            // The ready scan's own reading, so the line gives a ticket the halt
            // block's reason. §FS-rhei-run-report.3.1
            let spawns = scene.spawns(&loaded, live).judged_at(tally.last_read_at);
            scene.info(no_advancement_summary(&loaded.rhei, machines, &scene.rhei_scope, &spawns));
            (0usize, 0usize)
        } else {
            let terminal_count = terminal_task_count(&loaded.rhei, machines);
            let total_tasks = total_task_count(&loaded.rhei);
            let done = if spawned_nothing {
                format!("{} {}", tally.callback_transitions, M::CALLBACK_COUNT)
            } else {
                format!(
                    "{} agent(s), {} program(s) spawned",
                    tally.agents_spawned, tally.programs_spawned
                )
            };
            // An interrupted run did not complete; saying so twice — once as a
            // warning and once as "Run complete" — is worse than either.
            // §FS-rhei-run.3.2
            scene.info(if interrupted {
                format!("\nRun interrupted after {done}; {terminal_count}/{total_tasks} tasks in terminal state.")
            } else {
                format!("\nRun complete: {done}, {terminal_count}/{total_tasks} tasks in terminal state.")
            });
            for line in final_state_lines(&loaded.rhei) {
                scene.info(line);
            }
            (terminal_count, total_tasks)
        }
    };

    // §FS-rhei-run-json.2.1
    let stop = stopped.as_ref().and_then(|loaded| {
        run_stop_payload(&loaded.rhei, machines, opts, &scene.rhei_scope, idle.as_ref(), interrupted)
    });
    let accounting = if opts.dry_run() { None } else { mode.accounting(scene) };
    Ok(RunEnding { interrupted, terminal_count, total_tasks, stop, accounting })
}

/// Fail a finished, non-dry run that left in-scope work it could not advance.
/// §FS-rhei-run.4 §FS-rhei-panta.6.1
#[allow(clippy::too_many_arguments)]
fn halt_unless_finished<M: RunMode>(
    mode: &M,
    input: &Path,
    opts: &RunOptions,
    live: &LiveRunContext,
    workspace_root: &Path,
    runtime_dir: &Path,
    rhei_scope: &RheiScope,
    last_read_at: u64,
) -> MietteResult<()> {
    let loaded = load_run_plan(input)?;
    let (machines, settings) = (&live.machines, &live.settings);
    // The idle verdict's instant, so the halt cannot contradict it. §FS-rhei-run.5.1
    let spawns =
        SpawnSiteRoots::new(workspace_root, runtime_dir, &loaded, machines, Some(settings), opts)
            .judged_at(last_read_at);
    // §FS-rhei-panta.6.1: a narrowed run halts on in-scope work only —
    // out-of-scope tickets left non-terminal are not a failure.
    if scoped_unfinished_task_exists(&loaded.rhei, &machines.set, rhei_scope)
        && !remaining_work_is_only_gating_or_poll_blocked(
            &loaded.rhei,
            &machines.set,
            rhei_scope,
            &spawns,
        )
    {
        return Err(miette!(
            help = run_halt_help(&loaded.rhei, mode.halt_help(&loaded, &spawns, settings)?),
            "rhei run halted with non-terminal tasks remaining and no further advancement possible"
        ));
    }
    Ok(())
}
