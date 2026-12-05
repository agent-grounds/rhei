// The `rhei run` agent-mode work hook: what one pass does with the ready set
// the shared run driver hands it — claim, spawn and schedule agents and
// programs, advance callback-only tickets, and decide what the pass's outcome
// means for the next one.
//
// The run's own lifecycle is the driver's; collecting a pass's work, spawning
// and scheduling workers, and interpreting one invocation's exit are parts of
// their own beside this one. What stays here is the order they happen in.

// §AR-agent-orchestrator-workflow.3.3.2 §AR-source-file-size.3 §FS-rhei-run.3

/// Whether a pass that moved nothing must still go on: a ticket stepped out in
/// it, and another is still claimable, whether collected or deferred behind a
/// same-state claimant. Requiring a *new* stall bounds it, since each turn takes
/// one more ticket out. Every exit from a pass asks here. §FS-rhei-run.3.6
fn pass_stalled_with_more_claimable(
    stalled_tasks: &HashSet<String>,
    stalled_before_pass: usize,
    unpromptable_tasks: &HashSet<String>,
    unpromptable_before_pass: usize,
    agent_tasks: &[(String, String, String, ResolvedAgent)],
    program_tasks: &[(String, String, String, ResolvedProgram)],
    deferred_tasks: &BTreeSet<String>,
) -> bool {
    let newly_stalled = stalled_tasks.len() > stalled_before_pass
        || unpromptable_tasks.len() > unpromptable_before_pass;
    let claimable = |id: &String| !stalled_tasks.contains(id) && !unpromptable_tasks.contains(id);
    newly_stalled
        && (agent_tasks.iter().any(|entry| claimable(&entry.0))
            || program_tasks.iter().any(|entry| claimable(&entry.0))
            || deferred_tasks.iter().any(claimable))
}

/// Agent mode's free differences from callback mode. §AR-agent-orchestrator-workflow.3.3.2
const AGENT_MODE_ADVANCE: CallbackAdvancePolicy = CallbackAdvancePolicy {
    one_per_pass: false,
    narrate: false,
    // Every candidate may follow an advance that moved the plan.
    reload_each: true,
    manual_only_help: run_report_help,
};

/// The agent-mode work hook and the bookkeeping it keeps across passes.
#[derive(Default)]
struct AgentMode {
    snapshot_override: SnapshotOverrideRun,
    /// Left in the ready set, these would be re-picked every pass and the run
    /// would never reach their siblings.
    /// §FS-rhei-run.3: an uncomposable prompt fails its task, not the run.
    unpromptable_tasks: HashSet<String>,
    /// Tickets whose worker finished this pass without moving them. Both
    /// schedulers refill from the live ready set and would re-pick them at
    /// once; a stall takes one ticket out of the pass, it does not end the run.
    ///
    /// Keyed by ticket, not by (ticket, invocation), and that is the right grain
    /// even under fan-out: the completion condition is per invocation, so one
    /// invocation failing means the state cannot complete this pass however its
    /// siblings fare. §FS-rhei-run.3
    stalled_tasks: HashSet<String>,
    /// Retained across passes, including a poll's refused next look. §FS-rhei-run.3
    spawn_refusals: SpawnRefusals,
    /// Anything advanced since `stalled_tasks` was last emptied? A pass ends
    /// when every claimable ticket advanced or stalled; one that moved
    /// something earns the stalled ones another pass. §FS-rhei-run.3
    progress_since_stall_reset: bool,
    /// §FS-rhei-run.3.6: the stalls released only by an advance after them.
    empty_visit_holds: EmptyVisitHolds,
}

/// The work one agent-mode pass collected from its ready set.
// §FS-rhei-run.3 §FS-rhei-agents.1.4
#[derive(Default)]
struct AgentPassWork {
    agent_tasks: Vec<(String, String, String, ResolvedAgent)>,
    program_tasks: Vec<(String, String, String, ResolvedProgram)>,
    callback_tasks: Vec<CallbackCandidate>,
}

impl AgentMode {
    /// After a pass that moved nothing: sleep toward the next deadline due since
    /// the pass read its ready set. Returns whether it slept.
    /// §FS-rhei-run.5.1: the sleep is the continuous mode's.
    fn sleep_after_pass(
        &mut self,
        scene: &RunScene<'_>,
        tally: &mut RunTally,
        loaded: &LoadedPlan,
        live: &LiveRunContext,
        spawns: &SpawnSiteRoots<'_>,
        ready_at: u64,
    ) -> bool {
        if scene.opts.until_idle() {
            return false;
        }
        let (machines, scope) = (&live.machines.set, &scene.rhei_scope);
        let Some(deadline) =
            agent_deadline_since(&loaded.rhei, machines, &live.settings, scope, spawns, ready_at)
        else {
            return false;
        };
        // What the run waits on is published before it sleeps. §FS-rhei-run.5.1
        publish_run_activity(&scene.sink, &loaded.rhei, machines, scope, spawns, false);
        // A spent bound or a refused log name stays out of the sleep's passes. §FS-rhei-run.3.6.1
        self.empty_visit_holds
            .keep_held(&mut self.stalled_tasks, |id| spawn_still_halted(loaded, spawns, id));
        self.progress_since_stall_reset = false;
        tally.sleep_toward(scene, deadline, &Self::CADENCE);
        true
    }

    /// A state without `concurrent: true` holds one task at a time and the
    /// rest wait for a later pass; fan-out invocations of one task stay
    /// together. Deferred ticket ids join `deferred_tasks`. §FS-rhei-run.5.2
    fn claim_non_concurrent<W>(
        scene: &RunScene<'_>,
        machines: &ExecutionMachines,
        pass: u32,
        entries: Vec<(String, String, String, W)>,
        skip: impl Fn(&str) -> bool,
        deferred_tasks: &mut BTreeSet<String>,
    ) -> Vec<(String, String, String, W)> {
        let mut filtered = Vec::new();
        // Claimed per (machine source, state). §FS-rhei-run.5.2.1
        let mut claims = NonConcurrentClaims::default();
        let mut deferred: BTreeSet<String> = BTreeSet::new();
        for entry in entries {
            if skip(&entry.0) {
                continue;
            }
            if claims.admit(machines, &entry.0, &entry.2) {
                filtered.push(entry);
            } else {
                deferred.insert(entry.0);
            }
        }
        if !deferred.is_empty() {
            let deferred_vec: Vec<String> = deferred.iter().cloned().collect();
            scene.info(format!(
                "Deferred {} task(s) in non-concurrent states to a later pass: {}",
                deferred_vec.len(),
                deferred_vec.join(", ")
            ));
            scene.sink.emit(rhei_tui::RunEvent::TasksDeferred { pass, tasks: deferred_vec });
        }
        deferred_tasks.extend(deferred);
        filtered
    }
}

impl RunMode for AgentMode {
    const NAME: &'static str = "agent";
    const SUPERVISES_SUBPROCESSES: bool = true;
    // Re-check persisted deadlines and task states in short slices without
    // repeating the same foreground notice on every slice; a poll deadline is
    // minutes away and the token must not wait it out. §FS-rhei-run.3.3 §FS-rhei-run.3.2
    const CADENCE: DeadlineCadence = DeadlineCadence {
        attempt: "scheduled attempt",
        once_per_deadline: true,
        slice: Some(Duration::from_millis(500)),
    };
    const CALLBACK_COUNT: &'static str = "callback transition(s)";
    const WARNS_ON_INTERRUPT: bool = true;

    /// A provider-held ticket is not ready, so the sleep opens no pass for it.
    /// Only the continuous run sleeps; the others keep the scan.
    /// §FS-rhei-run.3 step 2 §FS-rhei-run.5.1
    fn narrow_ready<'p>(
        &mut self,
        scene: &RunScene<'_>,
        ready: Vec<&'p rhei_core::ast::Task>,
        loaded: &LoadedPlan,
        settings: &RheiSettings,
        spawns: &SpawnSiteRoots<'_>,
    ) -> Vec<&'p rhei_core::ast::Task> {
        if scene.opts.dry_run() || scene.opts.until_idle() {
            return ready;
        }
        // Nor one a deadline sleep kept for a spent bound or refused log name
        // not lifted since. §FS-rhei-run.3.6.1
        let kept_spent = self
            .empty_visit_holds
            .release_unspent(&mut self.stalled_tasks, |id| spawn_still_halted(loaded, spawns, id));
        without_provider_held_tickets(ready, loaded, settings, &scene.rhei_scope, spawns, kept_spent)
    }

    /// A poll's clock or a provider's reset can release a run that spawns.
    /// §FS-rhei-run.5.1.1
    fn pending_deadline(
        &self,
        scene: &RunScene<'_>,
        loaded: &LoadedPlan,
        live: &LiveRunContext,
        spawns: &SpawnSiteRoots<'_>,
    ) -> Option<u64> {
        earliest_pending_agent_deadline(
            &loaded.rhei,
            &live.machines.set,
            &live.settings,
            &scene.rhei_scope,
            spawns,
        )
    }

    fn pass(
        &mut self,
        scene: &RunScene<'_>,
        tally: &mut RunTally,
        live: &mut LiveRunContext,
        loaded: &LoadedPlan,
        ready: &[&rhei_core::ast::Task],
        ready_at: u64,
    ) -> MietteResult<PassEnd> {
        use rhei_tui::RunEvent;
        let (input, opts, pass) = (scene.input, scene.opts, tally.pass);
        let (workspace_root, runtime_dir) = (&scene.workspace_root, &scene.runtime_dir);
        // A ticket only counts as newly out of the running when it stepped out
        // here: a pass may continue past one, and only when it learned
        // something. §FS-rhei-run.3
        let stalled_before_pass = self.stalled_tasks.len();
        let unpromptable_before_pass = self.unpromptable_tasks.len();
        let plan_title = loaded.rhei.title.clone();
        let work = self.collect_pass_work(scene, live, loaded, ready)?;
        let AgentPassWork { agent_tasks, program_tasks, callback_tasks } = work;
        let run_programs_in_worker_pool = scene.max_parallel != 1;

        // Callback-only tickets first (fast, synchronous), every one of them.
        let mut advanced_any = {
            let (stalled, holds) = (&mut self.stalled_tasks, &mut self.empty_visit_holds);
            let mut on_withheld = |task_id: &str, plan: &LoadedPlan| {
                stalled.insert(task_id.to_string());
                holds.hold(task_id, workspace_root, &plan.task_roots);
            };
            advance_callback_only(
                scene,
                tally,
                &live.machines,
                loaded,
                &callback_tasks,
                &AGENT_MODE_ADVANCE,
                CallbackAdvanceHooks { visited: None, on_withheld: Some(&mut on_withheld) },
            )?
        };

        // Tickets a same-state claimant pushed to a later pass. They are still
        // claimable work, so the pass must not end while one is waiting on a
        // sibling that has since stalled. §FS-rhei-run.3
        let mut deferred_tasks: BTreeSet<String> = BTreeSet::new();
        let program_tasks = Self::claim_non_concurrent(
            scene,
            &live.machines,
            pass,
            program_tasks,
            |_| false,
            &mut deferred_tasks,
        );

        if !program_tasks.is_empty() && !run_programs_in_worker_pool {
            let (machines, settings) = (&live.machines, &live.settings);
            if opts.dry_run() {
                // Keep reporting selected agents after the program preview. §FS-rhei-run.4
                preview_pending_work(
                    input, machines, settings, opts, workspace_root, runtime_dir,
                    &program_tasks, &[], &scene.sink, &mut self.spawn_refusals,
                )?;
            } else {
                let mut progress = AgentPassProgress {
                    advanced_any: &mut advanced_any,
                    agents_spawned: &mut tally.agents_spawned,
                    programs_spawned: &mut tally.programs_spawned,
                    stalled_tasks: &mut self.stalled_tasks,
                    spawn_refusals: &mut self.spawn_refusals,
                    empty_visit_holds: &mut self.empty_visit_holds,
                    unpromptable_tasks: &mut self.unpromptable_tasks,
                };
                run_sequential_program_work_items(
                    &program_tasks,
                    &plan_title,
                    input,
                    machines,
                    settings,
                    opts,
                    live.executable_environment(),
                    workspace_root,
                    &scene.sink,
                    &mut progress,
                )
                // Keep the actual refusal for the fallback report. §FS-rhei-budgets.9
                .map_err(|error| scene.summary_sink.record_program_refusal(error))?;
            }
        }

        let pass_ended = |progressed: bool| scene.sink.emit(RunEvent::PassEnded { pass, progressed });
        if agent_tasks.is_empty() && (program_tasks.is_empty() || !run_programs_in_worker_pool) {
            if advanced_any {
                self.progress_since_stall_reset = true;
                pass_ended(true);
                return Ok(PassEnd::Continue);
            }
            if opts.dry_run() {
                pass_ended(false);
                return Ok(PassEnd::Stop);
            }
            // A refused or stalled ticket leaves the tickets deferred behind
            // it their pass. §FS-rhei-seal.8.4 §FS-rhei-run.3.6
            if pass_stalled_with_more_claimable(
                &self.stalled_tasks,
                stalled_before_pass,
                &self.unpromptable_tasks,
                unpromptable_before_pass,
                &agent_tasks,
                &program_tasks,
                &deferred_tasks,
            ) {
                pass_ended(false);
                return Ok(PassEnd::Continue);
            }
            // Nothing left that has not already stalled: the pass is over. If
            // it moved anything at all, the stalled tickets earn a fresh pass
            // rather than ending the run. §FS-rhei-run.3
            if self.progress_since_stall_reset
                && self.empty_visit_holds.release(&mut self.stalled_tasks, workspace_root, &loaded.task_roots)
            {
                self.progress_since_stall_reset = false;
                pass_ended(false);
                return Ok(PassEnd::Continue);
            }
            // The ready scan's own reading. §FS-rhei-run.5.1
            let spawns = scene.spawns(loaded, live).judged_at(ready_at);
            if self.sleep_after_pass(scene, tally, loaded, live, &spawns, ready_at) {
                return Ok(PassEnd::Continue);
            }
            scene.info("No program, agent, or callback-only tasks could advance.");
            pass_ended(false);
            return Ok(PassEnd::Stop);
        }

        // A state without `concurrent: true` holds one task at a time, the rest wait (§FS-rhei-run.5.2).
        let unpromptable = &self.unpromptable_tasks;
        let agent_tasks = Self::claim_non_concurrent(
            scene,
            &live.machines,
            pass,
            agent_tasks,
            |id| unpromptable.contains(id),
            &mut deferred_tasks,
        );

        // Determine which task ids to schedule this pass. `--parallel`
        // counts tasks; fanout invocations for a selected task stay together.
        let task_limit = if scene.max_parallel == 0 { usize::MAX } else { scene.max_parallel };
        let mut selected_task_ids = HashSet::new();
        let mut batch: Vec<(String, String, String, ResolvedAgent)> = Vec::new();
        for entry in &agent_tasks {
            if selected_task_ids.contains(&entry.0) {
                batch.push(entry.clone());
            } else if selected_task_ids.len() < task_limit {
                selected_task_ids.insert(entry.0.clone());
                batch.push(entry.clone());
            }
        }
        let snapshot_override_selection =
            self.snapshot_override.select(input, &live.machines, opts, &agent_tasks)?;

        if opts.dry_run() {
            preview_pending_work(
                input, &live.machines, &live.settings, opts, workspace_root, runtime_dir,
                if run_programs_in_worker_pool { &program_tasks } else { &[] },
                &batch, &scene.sink, &mut self.spawn_refusals,
            )?;
            pass_ended(false);
            return Ok(PassEnd::Stop);
        }

        let mut progress = AgentPassProgress {
            advanced_any: &mut advanced_any,
            agents_spawned: &mut tally.agents_spawned,
            programs_spawned: &mut tally.programs_spawned,
            stalled_tasks: &mut self.stalled_tasks,
            spawn_refusals: &mut self.spawn_refusals,
            empty_visit_holds: &mut self.empty_visit_holds,
            unpromptable_tasks: &mut self.unpromptable_tasks,
        };
        // Spawn agents (sequential or parallel). One ready ticket under `--parallel N > 1` still
        // goes to the pool, whose free slot takes work that becomes ready while it runs.
        // §FS-rhei-inflight-refill.1
        if batch.len() == 1 && !run_programs_in_worker_pool {
            // Sequential: spawn one agent at a time. Every way out of this
            // ticket's turn lands on the shared pass tail below, so one ticket
            // giving up never skips the decision about the pass. §FS-rhei-run.3
            run_sequential_agent_invocation(
                &batch[0],
                input,
                &live.machines,
                &live.settings,
                opts,
                live.executable_environment(),
                workspace_root,
                runtime_dir,
                &scene.identity.id,
                // §FS-rhei-budgets.7.2: all passes and roots borrow this run's owner.
                &scene.identity.budget,
                snapshot_override_selection,
                &scene.sink,
                scene.intervene.as_ref(),
                &mut progress,
            )?;
        } else {
            run_agent_worker_pool(
                &batch,
                &program_tasks,
                run_programs_in_worker_pool,
                task_limit,
                scene.frontend_parallel,
                pass,
                input,
                live,
                opts,
                workspace_root,
                runtime_dir,
                &scene.identity.id,
                snapshot_override_selection,
                &scene.sink,
                scene.intervene.as_ref(),
                &mut progress,
                scene.identity,
            )
            // Includes refusals during initial fill and later refills. §FS-rhei-budgets.9
            .map_err(|error| scene.summary_sink.record_program_refusal(error))?;
        }

        pass_ended(advanced_any);
        if advanced_any {
            self.progress_since_stall_reset = true;
            return Ok(PassEnd::Continue);
        }
        // Nothing moved, but a stalled ticket's siblings are still claimable:
        // keep going while one has not been tried. §FS-rhei-run.3.6
        if pass_stalled_with_more_claimable(
            &self.stalled_tasks,
            stalled_before_pass,
            &self.unpromptable_tasks,
            unpromptable_before_pass,
            &agent_tasks,
            &program_tasks,
            &deferred_tasks,
        ) {
            return Ok(PassEnd::Continue);
        }
        // Every claimable ticket has now advanced or stalled. A pass that moved
        // something earns the stalled ones another try; one that moved nothing
        // is where the run ends. §FS-rhei-run.3
        if self.progress_since_stall_reset
            && self.empty_visit_holds.release(&mut self.stalled_tasks, workspace_root, &loaded.task_roots)
        {
            self.progress_since_stall_reset = false;
            return Ok(PassEnd::Continue);
        }
        let loaded = load_run_plan(input)?;
        let spawns = scene.spawns(&loaded, live);
        if self.sleep_after_pass(scene, tally, &loaded, live, &spawns, ready_at) {
            return Ok(PassEnd::Continue);
        }
        Ok(PassEnd::Stop)
    }

    /// A refused pending invocation cannot predict success, even when other
    /// selected work could proceed. Its cause was streamed above. §FS-rhei-run.4
    fn dry_run_refusal(&self) -> Option<miette::Report> {
        (!self.spawn_refusals.entries.is_empty()).then(|| {
            miette!(
                help = "Follow the path and recovery guidance in each refusal above, then re-run this dry run.",
                "`rhei run` would refuse to spawn."
            )
        })
    }

    /// §FS-rhei-cost-accounting.7: `RunFinished` carries available run totals.
    fn accounting(&self, scene: &RunScene<'_>) -> Option<RunAccountingRollup> {
        let loaded = load_run_plan(scene.input).ok()?;
        match regenerate_accounting_indexes(&scene.workspace_root, &loaded.rhei) {
            Ok(summary) => summary,
            Err(err) => {
                scene.warn(format!("  warning: failed to finalize accounting rollups: {}", err));
                None
            }
        }
    }

    fn halt_help(
        &self,
        loaded: &LoadedPlan,
        spawns: &SpawnSiteRoots<'_>,
        settings: &RheiSettings,
    ) -> MietteResult<Option<String>> {
        self.spawn_refusals.halt_help(&loaded.rhei, spawns, settings)
    }
}

/// Agent-driven execution mode: spawn coding agents for tasks, or preview the
/// same pending spawn plans without executing them. §FS-rhei-run.4
fn run_agent_mode(
    input: &Path,
    live: &mut LiveRunContext,
    opts: &RunOptions,
    max_parallel: usize,
    initial_warnings: &[String],
    identity: &RunIdentity,
) -> MietteResult<()> {
    drive_run(input, live, opts, max_parallel, initial_warnings, identity, AgentMode::default())
}
