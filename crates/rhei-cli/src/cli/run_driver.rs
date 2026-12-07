// The one `rhei run` lifecycle both execution modes share: run-wide setup, the
// pass loop up to the point a pass has work to do, and the run's ending.
//
// What an execution mode adds is its `RunMode` hook; everything else is written
// here once, so agent mode and callback mode cannot drift apart unseen. How the
// run ends — the summary, the report and the halt — is the part beside this one.

// §AR-agent-orchestrator-workflow.3.3.2 §AR-source-file-size.3 §FS-rhei-run.3

/// How a pass ended, as the mode that worked it decides.
enum PassEnd {
    /// Take another pass.
    Continue,
    /// The run is over.
    Stop,
}

/// How the driver sleeps toward the next pending deadline: a free per-mode
/// difference, so a parameter rather than a second sleep. §FS-rhei-run.5.1
// §AR-agent-orchestrator-workflow.3.3.2
struct DeadlineCadence {
    /// What the line says the run sleeps until.
    attempt: &'static str,
    /// Announce one deadline once, rather than on every wake toward it.
    once_per_deadline: bool,
    /// The longest one sleep lasts before the run checkpoints again; `None`
    /// sleeps the whole interval. Either way Ctrl+C ends it. §FS-rhei-run.3.2
    slice: Option<Duration>,
}

/// What one execution mode adds to the run driver: the operations the other
/// mode does not have, and the free differences between the two as constants.
// §AR-agent-orchestrator-workflow.3.3.2 §FS-rhei-run.3
trait RunMode {
    /// The mode the run report and its fallback name. §FS-rhei-run-report.1
    const NAME: &'static str;
    /// Whether the run spawns supervised subprocesses, so a
    /// `RunSubprocessGuard` must own them. §FS-rhei-run.3.2 §FS-rhei-run-tui.1.5.7
    const SUPERVISES_SUBPROCESSES: bool;
    /// How the driver sleeps toward a deadline. §FS-rhei-run.5.1
    const CADENCE: DeadlineCadence;
    /// What the closing line counts callback-only transitions as, when the run
    /// spawned nothing. §FS-rhei-run-report.3.1
    const CALLBACK_COUNT: &'static str;
    /// Whether an interrupted run says, before its summary, what the
    /// interruption left behind. §FS-rhei-run.3.2
    const WARNS_ON_INTERRUPT: bool;

    /// Take out of a ready set what this mode must not open a pass for.
    fn narrow_ready<'p>(
        &mut self,
        _scene: &RunScene<'_>,
        ready: Vec<&'p rhei_core::ast::Task>,
        _loaded: &LoadedPlan,
        _settings: &RheiSettings,
        _spawns: &SpawnSiteRoots<'_>,
    ) -> Vec<&'p rhei_core::ast::Task> {
        ready
    }

    /// The deadline an empty ready set sleeps toward, on the one deadline scan
    /// a run has whichever mode executes it. §FS-rhei-run.5.1.1
    fn pending_deadline(
        &self,
        scene: &RunScene<'_>,
        loaded: &LoadedPlan,
        live: &LiveRunContext,
        spawns: &SpawnSiteRoots<'_>,
    ) -> Option<u64>;

    /// Work one pass over a non-empty ready set the driver already announced,
    /// ending it with `PassEnded`.
    fn pass(
        &mut self,
        scene: &RunScene<'_>,
        tally: &mut RunTally,
        live: &mut LiveRunContext,
        loaded: &LoadedPlan,
        ready: &[&rhei_core::ast::Task],
        ready_at: u64,
    ) -> MietteResult<PassEnd>;

    /// Why a dry run cannot predict success beyond what the driver knows.
    /// §FS-rhei-run.4
    fn dry_run_refusal(&self) -> Option<miette::Report> {
        None
    }

    /// This run's cost rollup, read after its summary. §FS-rhei-cost-accounting.7
    fn accounting(&self, _scene: &RunScene<'_>) -> Option<RunAccountingRollup> {
        None
    }

    /// What the halt error adds about refusals the run met. §FS-rhei-run.3.4
    fn halt_help(
        &self,
        _loaded: &LoadedPlan,
        _spawns: &SpawnSiteRoots<'_>,
        _settings: &RheiSettings,
    ) -> MietteResult<Option<String>> {
        Ok(None)
    }
}

/// What the run has done so far: the driver reports from it, and each mode's
/// pass advances it. §AR-agent-orchestrator-workflow.3.3.2
#[derive(Default)]
struct RunTally {
    pass: u32,
    agents_spawned: u32,
    programs_spawned: u32,
    /// Advances that ran no subprocess, in either mode. §FS-rhei-run.3
    callback_transitions: u32,
    /// Manual-only tasks reported by a dry run; the command still exits
    /// non-zero once the scan is complete. §FS-rhei-run.4
    manual_only_dry_run: Vec<String>,
    /// Set when the pass loop found nothing to schedule and at least one
    /// remaining ticket needs a human, so a dry run ends the way the real run
    /// does. §FS-rhei-run.4
    halted_needs_human: bool,
    /// The instant of the last reading the loop decided on, which the stopping
    /// decision after it judges at. §FS-rhei-run.5.1
    last_read_at: u64,
    /// One-time notice so the gate wait does not spam the journal each tick.
    awaiting_gate_announced: bool,
    /// The deadline a sleep last announced. §FS-rhei-run.3.3
    awaiting_deadline_announced: Option<u64>,
}

impl RunTally {
    /// Sleep toward `deadline` with the mode's cadence, the one sleep both the
    /// empty ready set and a pass that ends waiting on a clock take.
    /// §FS-rhei-run.5.1 §FS-rhei-run.3.2
    fn sleep_toward(&mut self, scene: &RunScene<'_>, deadline: u64, cadence: &DeadlineCadence) {
        let sleep_secs = deadline.saturating_sub(current_unix_secs()).max(1);
        if !cadence.once_per_deadline || self.awaiting_deadline_announced != Some(deadline) {
            scene.info(format!(
                "No ready tasks; sleeping {}s until the next {}.",
                sleep_secs, cadence.attempt
            ));
            self.awaiting_deadline_announced = Some(deadline);
        }
        let interval = Duration::from_secs(sleep_secs);
        interruptible_sleep(cadence.slice.map_or(interval, |slice| interval.min(slice)));
    }
}

/// What every part of one run reads and none changes.
struct RunScene<'a> {
    input: &'a Path,
    opts: &'a RunOptions,
    identity: &'a RunIdentity,
    max_parallel: usize,
    frontend_parallel: u16,
    workspace_root: PathBuf,
    runtime_dir: PathBuf,
    /// §FS-rhei-panta.6.1: `--rhei` narrows candidates, not prior resolution.
    rhei_scope: RheiScope,
    sink: Arc<dyn rhei_tui::EventSink>,
    /// Held past the frontend drop so the end-of-run summary can read per-task
    /// activity after the TUI restores the terminal. §FS-rhei-run-report.3
    summary_sink: Arc<SummarySink>,
    /// §AR-rhei-viz-flow.7: present only when the dashboard is live; each
    /// spawned agent's stdin is registered here so `/intervene` reaches it.
    intervene: Option<Arc<RunInterveneSink>>,
}

impl RunScene<'_> {
    fn info(&self, text: impl Into<String>) {
        emit_run_message(&self.sink, rhei_tui::MessageLevel::Info, text);
    }

    fn warn(&self, text: impl Into<String>) {
        emit_run_message(&self.sink, rhei_tui::MessageLevel::Warn, text);
    }

    /// The roots this run's spawn sites plan under for `loaded`, read now.
    /// §AR-rhei-panta.5 §FS-rhei-run.5.1
    fn spawns<'s>(&'s self, loaded: &'s LoadedPlan, live: &'s LiveRunContext) -> SpawnSiteRoots<'s> {
        SpawnSiteRoots::new(
            &self.workspace_root,
            &self.runtime_dir,
            loaded,
            &live.machines,
            Some(&live.settings),
            self.opts,
        )
    }
}

/// Run `input` to its end in one execution mode: the lifecycle and pass loop
/// both modes share, with `mode` working each pass. §AR-agent-orchestrator-workflow.3.3.2
#[allow(clippy::too_many_arguments)]
fn drive_run<M: RunMode>(
    input: &Path,
    live: &mut LiveRunContext,
    opts: &RunOptions,
    layout: &LayoutParallel,
    initial_warnings: &[String],
    identity: &RunIdentity,
    mut mode: M,
) -> MietteResult<()> {
    use rhei_tui::RunEvent;
    let max_parallel = layout.parallel;

    let workspace_root = run_execution_root(input);
    let runtime_dir = workspace_root.join("runtime");
    let command = current_command_line();
    let initial = load_run_plan(input)?;
    let initial_total_tasks = total_task_count(&initial.rhei);
    let initial_states = collect_initial_states(&initial.rhei, &live.machines.set);
    // Declared before the frontend so it drops *after* the terminal is restored,
    // and disarmed once the full report is written. §FS-rhei-run-report.1

    // §FS-rhei-run.2.7: one identity per run, so report and descriptor name one run.
    let mut report_guard = RunReportGuard {
        input,
        machines: live.machines.clone(),
        opts,
        runtime_dir: runtime_dir.clone(),
        run_started: identity.started,
        run_started_wall: identity.started_wall,
        run_id: identity.id.clone(),
        workspace_root: workspace_root.clone(),
        command: command.clone(),
        parallel: max_parallel,
        parallel_lowered: layout.lowered.clone(),
        mode: M::NAME,
        initial_states: initial_states.clone(),
        dry_run: opts.dry_run(),
        summary: None,
        armed: true,
    };
    // This run's copy of "the run is ending abnormally", raised by the subprocess
    // guard on its way out. A mode with no guard never raises it, so the surface
    // leaves on a signal alone. §FS-rhei-run-tui.1.5.7
    let run_shutdown = RunShutdown::default();
    let frontend_parallel = max_parallel.max(1).min(u16::MAX as usize) as u16;
    let frontend = start_run_frontend(
        &workspace_root,
        input,
        &live.machines,
        opts,
        frontend_parallel,
        initial_total_tasks,
        &run_shutdown,
        identity,
    );
    // Declared after the frontend so it drops *before* it: the surface must
    // learn the run is unwinding before it decides whether to park.
    // §FS-rhei-run.3.2 §FS-rhei-run-tui.1.5.7
    let mut subprocess_guard =
        M::SUPERVISES_SUBPROCESSES.then(|| RunSubprocessGuard::install(run_shutdown));
    let scene = RunScene {
        input,
        opts,
        identity,
        max_parallel,
        frontend_parallel,
        workspace_root,
        runtime_dir,
        rhei_scope: rhei_scope_set(opts.rhei_scope()),
        sink: frontend.sink.clone(),
        summary_sink: frontend.summary.clone(),
        intervene: frontend.intervene.clone(),
    };
    // Route leaf-helper diagnostics through the frontend for the run's duration
    // instead of letting them write straight to the terminal and corrupt the
    // TUI. §FS-rhei-run-tui.1.8
    let diag_guard = RunDiagGuard::install(scene.sink.clone());
    report_guard.summary = Some(scene.summary_sink.clone());
    let dashboard_enabled = frontend.dashboard.is_some();
    scene.sink.emit(RunEvent::RunStarted {
        run_id: identity.id.clone(),
        workspace: scene.workspace_root.clone(),
        parallel: frontend_parallel,
        total_tasks: initial_total_tasks,
        provenance: identity.provenance.clone(),
    });
    emit_initial_validation_warnings(&scene.sink, initial_warnings);
    frontend.announce_dashboard();

    scene.info(format!(
        "Running {} '{}' with {} task(s) ({} terminal at start).",
        if workspace::is_workspace(input) { "workspace" } else { "plan" },
        initial.rhei.title,
        initial_total_tasks,
        terminal_task_count(&initial.rhei, &live.machines.set)
    ));
    scene.info(format!("Initial states: {}", format_state_counts(&initial.rhei)));
    drop(initial);

    let mut tally = RunTally { last_read_at: current_unix_secs(), ..RunTally::default() };
    if scene.rhei_scope.is_some() {
        // The pre-launch stdout scope report is hidden while the TUI holds the
        // alternate screen, so the journal repeats it where an interactive run
        // can see it. §FS-rhei-panta.6
        scene.info(format!("Scope: narrowed to {}", scope_label(&scene.rhei_scope)));
    }

    loop {
        // Schedule nothing new once the run is interrupted; in-flight
        // invocations have already ended themselves. §FS-rhei-run.3.2
        if interrupt_requested() {
            // Through the journal, not stderr: when no subprocess is in flight
            // the operator may still be looking at a live TUI. §FS-rhei-run-tui.1.8
            if let Some(notice) = take_interruption_announcement() {
                scene.warn(notice);
            }
            break;
        }
        // This is both the ordinary graph reload and the admission checkpoint,
        // so a final producer action becomes visible before the next scheduling
        // or stopping decision. §FS-rhei-panta.6.2 §FS-rhei-run.3
        let (loaded, admitted) = live.checkpoint(input, &scene.workspace_root, opts, identity)?;
        if !admitted.is_empty() {
            for line in admission_checkpoint_lines(&admitted, &scene.rhei_scope) {
                scene.info(line);
            }
            report_guard.machines = live.machines.clone();
        }
        let scope = &scene.rhei_scope;
        // §AR-rhei-panta.5 §FS-rhei-run.5.1: every look at this pass's ready set — scan,
        // held tickets, halt report — resolves artifacts under the roots the loaded plan
        // gives its tickets, and asks a poll what its spawn site would.
        let spawns = scene.spawns(&loaded, live);
        let machines = &live.machines.set;
        tally.last_read_at = spawns.read_at;
        let ready = narrow_to_rhei_scope(
            find_runnable_tasks_with_options(&loaded.rhei, machines, &spawns, &HashSet::new()),
            scope,
        );
        let ready = mode.narrow_ready(&scene, ready, &loaded, &live.settings, &spawns);
        // Published from this reading before the run dispatches, sleeps or parks on a gate.
        // §FS-rhei-run.5.1 §FS-rhei-run-headless.2.1
        publish_run_activity(&scene.sink, &loaded.rhei, machines, scope, &spawns, !ready.is_empty());
        if ready.is_empty() {
            if !opts.dry_run() {
                // Interactive TUI: stay alive only when human gates are the
                // remaining blocker, so unrelated stuck work still reaches the
                // normal halt/error path. §FS-rhei-run-tui.1.5.5
                if opts.waits_for_human_gates(frontend.is_tui)
                    && should_wait_for_human_gate(&loaded.rhei, machines, scope, &spawns)
                {
                    if !tally.awaiting_gate_announced {
                        scene.info(awaiting_gate_notice(frontend.is_tui));
                        tally.awaiting_gate_announced = true;
                    }
                    // Sliced, so Ctrl+C ends the wait. §FS-rhei-run.3.2
                    interruptible_sleep(Duration::from_millis(500));
                    continue;
                }
                // Selected, the checkpoint above is the last one there is: the
                // run returns instead of sleeping. §FS-rhei-run.3 §FS-rhei-run.5.1
                if !opts.until_idle() {
                    if let Some(deadline) = mode.pending_deadline(&scene, &loaded, live, &spawns) {
                        tally.sleep_toward(&scene, deadline, &M::CADENCE);
                        continue;
                    }
                }
            }
            // Nothing schedulable on the first pass: without this the loop
            // exits having explained nothing, and a dry run reported success
            // on a project the real run halts on. §FS-rhei-run.4
            if tally.pass == 0 {
                // The same roots the ready-set scan just used, so a halt line
                // names the file it looked for. §AR-rhei-panta.5
                let (lines, needs_human) =
                    halted_task_report(&loaded.rhei, machines, scope, input, &spawns);
                if !lines.is_empty() {
                    scene.info("\nNothing to schedule. Why each remaining ticket is not moving:");
                    for line in &lines {
                        scene.info(format!("  {line}"));
                    }
                }
                tally.halted_needs_human = needs_human;
            }
            break;
        }
        // Made progress this pass; re-arm the gate-wait notice for any later gate.
        tally.awaiting_gate_announced = false;

        tally.pass += 1;
        scene.sink.emit(RunEvent::PassStarted {
            pass: tally.pass,
            ready: ready.iter().map(|task| task.id.to_string()).collect(),
        });
        scene.info(format!(
            "\nPass {}: {} ready, {} terminal, {} total.",
            tally.pass,
            ready.len(),
            terminal_task_count(&loaded.rhei, machines),
            total_task_count(&loaded.rhei)
        ));
        scene.info(format!("Ready: {}", format_ready_tasks(&ready)));
        // A ticket someone already claimed is ready but unschedulable; saying
        // nothing made it look like it was not ready at all. §FS-rhei-run.3
        let held = narrow_to_rhei_scope(find_held_tasks(&loaded.rhei, machines, &spawns), scope);
        if !held.is_empty() {
            scene.info(format!("Held by an assignee, so not scheduled: {}", format_held_tasks(&held)));
        }
        // §FS-rhei-supervision.3.4: a dry run is what an author reads to
        // understand a machine, and the barrier is otherwise invisible in it.
        if opts.dry_run() {
            for line in format_supervisor_holds(&loaded.rhei, machines, scope) {
                scene.info(line);
            }
        }
        // A poll that falls due after the instant `ready` was read at is not in it.
        // §FS-rhei-run.3.6 §FS-rhei-run.5.1
        let ready_at = spawns.read_at;
        let end = mode.pass(&scene, &mut tally, live, &loaded, &ready, ready_at)?;
        // A pass may admit members of its own (the worker pool's refills), and
        // the fallback report must name their machines. §FS-rhei-run.3
        report_guard.machines = live.machines.clone();
        if matches!(end, PassEnd::Stop) {
            break;
        }
    }

    let ending = conclude_run(&mode, &scene, &tally, live)?;
    let evidence_manifest = finish_evidence_at_loop_end(
        input,
        &scene.workspace_root,
        &scene.runtime_dir,
        &live.machines,
        &live.settings,
        &scene.rhei_scope,
        ending.interrupted,
        tally.last_read_at,
        opts,
    );
    scene.sink.emit(RunEvent::RunFinished {
        summary: rhei_tui::RunSummary {
            agents_spawned: tally.agents_spawned,
            programs_spawned: tally.programs_spawned,
            terminal_tasks: ending.terminal_count,
            total_tasks: ending.total_tasks,
            // §FS-rhei-run-report.2.1: this run's own rollup is the strip's
            // headline; the workspace lifetime total rides beside it.
            accounting: ending.accounting.as_ref().map(|rollup| rollup.run.clone()),
            workspace_accounting: ending
                .accounting
                .and_then(|rollup| rollup.workspace)
                .map(Box::new),
            stop: ending.stop.clone(),
            evidence_manifest,
        },
    });
    // The loop reached the point where it writes a report, so the finished
    // surface keeps its operator. §FS-rhei-run-tui.1.5.7
    if let Some(guard) = subprocess_guard.as_mut() {
        guard.finished();
    }
    frontend.write_frozen_dashboard();
    drop(diag_guard);
    drop(scene.sink);
    drop(frontend);

    // The durable report (none under --dry-run, §FS-rhei-run-report.3.5) and the
    // console summary or `Report:` pointer (§FS-rhei-run-report.3.4); disarmed
    // after, so the fallback fires only on an early error. §FS-rhei-run-report.1
    emit_run_report(
        input,
        &live.machines,
        opts,
        &scene.summary_sink,
        &scene.runtime_dir,
        RunStats {
            agents_spawned: tally.agents_spawned,
            programs_spawned: tally.programs_spawned,
            callback_only: tally.callback_transitions,
            duration: Some(identity.started.elapsed()),
            dashboard: frozen_dashboard_relative_path(
                dashboard_enabled,
                &scene.runtime_dir,
                &scene.workspace_root,
            ),
            run_id: identity.id.clone(),
            started_at: Some(identity.started_wall),
            workspace_root: scene.workspace_root.clone(),
            command,
            parallel: max_parallel,
            parallel_lowered: layout.lowered.clone(),
            mode: M::NAME,
            initial_states,
            dry_run: opts.dry_run(),
            interrupted: ending.interrupted,
            stop: ending.stop,
        },
    );
    report_guard.disarm();

    // An interrupted run is not a halt: it was told to stop, and the exit code
    // already names the signal. The reading the report used, so the halt
    // decision and the report cannot disagree. §FS-rhei-run.3.2
    if ending.interrupted || opts.dry_run() {
        return Ok(());
    }
    halt_unless_finished(&mode, input, opts, live, &scene.workspace_root, &scene.runtime_dir, &scene.rhei_scope, tally.last_read_at)
}
