// How much of the pass runs at once and which items get the capacity: the
// initial fill from the pass batch, the release of a finished worker's slot,
// and the refill that re-reads the live ready set when capacity frees up —
// and the non-concurrent key all three, and the pass's first fill, admit by.
//
// Its own part because capacity is the one decision every parallel invocation
// shares, while spawning next door concerns a single item.

// §AR-source-file-size.3 §FS-rhei-run.3 §FS-rhei-run.5.2.1

/// The ticket limit `--parallel <n>` sets, `0` being unlimited. §FS-rhei-run.5.3
fn parallel_task_limit(parallel: usize) -> usize {
    if parallel == 0 { usize::MAX } else { parallel }
}

/// How many more tickets `--parallel` lets start beside `active` running ones:
/// it counts tickets, not their arms, and `usize::MAX` is unlimited. The one
/// answer the pass's first fill, every refill and `rhei schedule` read.
/// §FS-rhei-run.5.3 §AR-agent-orchestrator-workflow.3.3.3
fn free_task_capacity(task_limit: usize, active: usize) -> usize {
    if task_limit == usize::MAX {
        usize::MAX
    } else {
        task_limit.saturating_sub(active)
    }
}

/// One admission round under a ticket capacity: work items arrive in the
/// scheduler's order, a ticket's first item takes a place while one is free,
/// and its later items (its fan-out arms) follow it in. §FS-rhei-run.5.3
/// §AR-agent-orchestrator-workflow.3.3.3
struct TaskAdmission {
    capacity: usize,
    selected: HashSet<String>,
}

impl TaskAdmission {
    fn new(capacity: usize) -> Self {
        Self { capacity, selected: HashSet::new() }
    }

    /// Whether an item of `task_id` starts in this round.
    fn admit(&mut self, task_id: &str) -> bool {
        if self.selected.contains(task_id) {
            return true;
        }
        if self.selected.len() >= self.capacity {
            return false;
        }
        self.selected.insert(task_id.to_string());
        true
    }
}

struct ParallelScheduleOutcome {
    spawned: usize,
    advanced: bool,
    /// Work items the scheduler could not start and that nothing routed
    /// elsewhere — unavailable required tooling with no rule, a ticket that left
    /// the plan. Still "ready", so unrecorded they are re-attempted on every
    /// freed slot for the rest of the pass.
    // §FS-rhei-run.3
    skipped: Vec<String>,
    /// The part of `skipped` whose plan was refused, such as for a taken log
    /// name: halted evidence for the in-flight slice. §FS-rhei-run.3.6.2
    /// §FS-rhei-inflight-refill.5.2
    plan_refused: Vec<String>,
}

impl ParallelScheduleOutcome {
    /// Nothing scheduled, nothing skipped.
    fn none() -> Self {
        Self { spawned: 0, advanced: false, skipped: Vec::new(), plan_refused: Vec::new() }
    }
}

#[allow(clippy::too_many_arguments)]
fn schedule_agent_work_items(
    items: Vec<AgentWorkItem>,
    max_new_tasks: usize,
    unpromptable: &mut HashSet<String>,
    tx: &std::sync::mpsc::Sender<ParallelAgentThreadMessage>,
    input: &Path,
    machines: &ExecutionMachines,
    settings: &RheiSettings,
    opts: &RunOptions,
    executable_environment: &Arc<RunningExecutableEnvironment>,
    workspace_root: &Path,
    runtime_dir: &Path,
    run_id: &str,
    // §FS-rhei-budgets.7.2: initial fills and refills retain the run's entitlement.
    budget_run: &BudgetRun,
    snapshot_override_selection: Option<&SnapshotOverrideRunSelection>,
    sink: &Arc<dyn rhei_tui::EventSink>,
    spawn_refusals: &mut SpawnRefusals,
    intervene: Option<&Arc<RunInterveneSink>>,
    free_slots: &mut BTreeSet<rhei_tui::Slot>,
    next_extra_slot: &mut rhei_tui::Slot,
    active_invocation_counts: &mut HashMap<String, usize>,
    nonconcurrent_in_flight: &mut NonConcurrentInFlight,
    handles: &mut Vec<std::thread::JoinHandle<()>>,
) -> MietteResult<ParallelScheduleOutcome> {
    let mut admission = TaskAdmission::new(max_new_tasks);
    let mut spawned = 0usize;
    let mut advanced = false;
    let mut skipped = Vec::new();
    let mut plan_refused = Vec::new();

    for item in items {
        // §FS-rhei-seal.8.2: before a slot or bound admission; a refused start is a stall.
        if strict_refuses_start(&item.task_id_str, &item.current_state)? {
            skipped.push(item.task_id_str.clone());
            continue;
        }
        if !admission.admit(&item.task_id_str) {
            continue;
        }

        let slot = take_parallel_slot(free_slots, next_extra_slot);
        // Read fresh for each spawn: the set is what is running *now*, and the
        // loop adds to it as it goes. §FS-rhei-memory.4.3
        let run_in_flight: BTreeSet<String> =
            active_invocation_counts.keys().cloned().collect();
        match spawn_parallel_agent_work_item(
            &item,
            slot,
            tx.clone(),
            input,
            machines,
            settings,
            opts,
            Arc::clone(executable_environment),
            workspace_root,
            runtime_dir,
            run_id,
            budget_run,
            snapshot_override_selection,
            sink,
            spawn_refusals,
            intervene,
            &run_in_flight,
        )? {
            ParallelAgentSpawnOutcome::Spawned(spawned_agent) => {
                *active_invocation_counts.entry(spawned_agent.task_id_str.clone()).or_insert(0) += 1;
                nonconcurrent_in_flight.hold(machines, &spawned_agent.task_id_str, &spawned_agent.state_name);
                handles.push(spawned_agent.handle);
                spawned += 1;
            }
            ParallelAgentSpawnOutcome::Advanced => {
                free_slots.insert(slot);
                advanced = true;
            }
            ParallelAgentSpawnOutcome::Skipped => {
                free_slots.insert(slot);
                skipped.push(item.task_id_str.clone());
            }
            ParallelAgentSpawnOutcome::PlanRefused => {
                free_slots.insert(slot);
                skipped.push(item.task_id_str.clone());
                plan_refused.push(item.task_id_str.clone());
            }
            ParallelAgentSpawnOutcome::Unpromptable(task_id) => {
                free_slots.insert(slot);
                unpromptable.insert(task_id);
            }
        }
    }

    Ok(ParallelScheduleOutcome { spawned, advanced, skipped, plan_refused })
}

#[allow(clippy::too_many_arguments)]
fn schedule_program_work_items(
    items: Vec<ProgramWorkItem>,
    max_new_tasks: usize,
    tx: &std::sync::mpsc::Sender<ParallelAgentThreadMessage>,
    input: &Path,
    machines: &ExecutionMachines,
    settings: &RheiSettings,
    executable_environment: &Arc<RunningExecutableEnvironment>,
    workspace_root: &Path,
    run_id: &str,
    sink: &Arc<dyn rhei_tui::EventSink>,
    spawn_refusals: &mut SpawnRefusals,
    free_slots: &mut BTreeSet<rhei_tui::Slot>,
    next_extra_slot: &mut rhei_tui::Slot,
    active_invocation_counts: &mut HashMap<String, usize>,
    nonconcurrent_in_flight: &mut NonConcurrentInFlight,
    handles: &mut Vec<std::thread::JoinHandle<()>>,
) -> MietteResult<ParallelScheduleOutcome> {
    let mut admission = TaskAdmission::new(max_new_tasks);
    let mut spawned = 0usize;
    let advanced = false;
    let mut skipped = Vec::new();
    let mut plan_refused = Vec::new();

    for item in items {
        // §FS-rhei-seal.8.2: before a slot or bound admission; a refused start is a stall.
        if strict_refuses_start(&item.task_id_str, &item.current_state)? {
            skipped.push(item.task_id_str.clone());
            continue;
        }
        if !admission.admit(&item.task_id_str) {
            continue;
        }

        let slot = take_parallel_slot(free_slots, next_extra_slot);
        match spawn_parallel_program_work_item(
            &item,
            slot,
            tx.clone(),
            input,
            machines,
            settings,
            Arc::clone(executable_environment),
            workspace_root,
            run_id,
            sink,
            spawn_refusals,
        )? {
            ParallelProgramSpawnOutcome::Spawned(spawned_program) => {
                *active_invocation_counts
                    .entry(spawned_program.task_id_str.clone())
                    .or_insert(0) += 1;
                nonconcurrent_in_flight.hold(machines, &spawned_program.task_id_str, &spawned_program.state_name);
                handles.push(spawned_program.handle);
                spawned += 1;
            }
            ParallelProgramSpawnOutcome::Skipped => {
                free_slots.insert(slot);
                skipped.push(item.task_id_str.clone());
            }
            ParallelProgramSpawnOutcome::PlanRefused => {
                free_slots.insert(slot);
                skipped.push(item.task_id_str.clone());
                plan_refused.push(item.task_id_str.clone());
            }
        }
    }

    Ok(ParallelScheduleOutcome { spawned, advanced, skipped, plan_refused })
}

fn release_parallel_worker(
    task_id_str: &str,
    state_name: &str,
    slot: rhei_tui::Slot,
    free_slots: &mut BTreeSet<rhei_tui::Slot>,
    active_invocation_counts: &mut HashMap<String, usize>,
    nonconcurrent_in_flight: &mut NonConcurrentInFlight,
) {
    free_slots.insert(slot);
    if let Some(count) = active_invocation_counts.get_mut(task_id_str) {
        *count = count.saturating_sub(1);
        if *count == 0 {
            active_invocation_counts.remove(task_id_str);
        }
    }
    nonconcurrent_in_flight.release(task_id_str, state_name);
}

#[allow(clippy::too_many_arguments)]
fn refill_parallel_worker_pool(
    unpromptable: &mut HashSet<String>,
    stalled: &HashSet<String>,
    pass: u32,
    task_limit: usize,
    tx: &std::sync::mpsc::Sender<ParallelAgentThreadMessage>,
    input: &Path,
    live: &mut LiveRunContext,
    opts: &RunOptions,
    workspace_root: &Path,
    runtime_dir: &Path,
    run_id: &str,
    snapshot_override_selection: Option<&SnapshotOverrideRunSelection>,
    sink: &Arc<dyn rhei_tui::EventSink>,
    spawn_refusals: &mut SpawnRefusals,
    intervene: Option<&Arc<RunInterveneSink>>,
    free_slots: &mut BTreeSet<rhei_tui::Slot>,
    next_extra_slot: &mut rhei_tui::Slot,
    active_invocation_counts: &mut HashMap<String, usize>,
    nonconcurrent_in_flight: &mut NonConcurrentInFlight,
    handles: &mut Vec<std::thread::JoinHandle<()>>,
    identity: &RunIdentity,
    inflight: &mut InflightRefill,
) -> MietteResult<(ParallelScheduleOutcome, Option<LoadedPlan>)> {
    // A freed slot is not refilled once the run is interrupted: the shutdown
    // drains what is in flight, it does not start more. §FS-rhei-run.3.2
    if interrupt_requested() {
        return Ok((ParallelScheduleOutcome::none(), None));
    }
    // Program and agent work share live capacity.
    // Each completion, and each slice that saw a move, reloads the ready set.
    // §FS-rhei-run.3 §FS-rhei-programs.6.3 §FS-rhei-inflight-refill.3
    let task_capacity = free_task_capacity(task_limit, active_invocation_counts.len());
    if task_capacity == 0 {
        return Ok((ParallelScheduleOutcome::none(), None));
    }

    // Refresh and initialize new members before reusing a freed slot;
    // admission never enlarges the pool. §FS-rhei-run.3 §FS-rhei-run.5
    let checked = inflight
        .load(input)
        .and_then(|loaded| live.checkpoint_loaded(loaded, input, workspace_root, opts, identity));
    let (reloaded, admitted) = match checked {
        Ok(checked) => checked,
        // A slice starts, stops, restores and prints nothing. §FS-rhei-inflight-refill.4
        Err(_) if inflight.slicing => return Ok((ParallelScheduleOutcome::none(), None)),
        Err(err) => return Err(err),
    };
    // The scope the ready set is narrowed by decides what the line calls them. §FS-rhei-panta.6.2.1
    for line in admission_checkpoint_lines(&admitted, &rhei_scope_set(opts.rhei_scope())) {
        emit_run_message(sink, rhei_tui::MessageLevel::Info, line);
    }
    let machines = &live.machines;
    let settings = &live.settings;
    let active_task_ids = active_invocation_counts.keys().cloned().collect::<HashSet<_>>();
    let (program_items, program_deferred) = collect_ready_program_work_items(
        &reloaded,
        machines,
        settings,
        opts,
        TicketWorkSites::new(workspace_root, runtime_dir, ArtifactObservation::DISK),
        &active_task_ids,
        stalled,
        nonconcurrent_in_flight,
    )?;
    inflight.report_deferred(true, program_deferred, pass, sink);

    let program_outcome = schedule_program_work_items(
        program_items,
        task_capacity,
        tx,
        input,
        machines,
        settings,
        live.executable_environment(),
        workspace_root,
        run_id,
        sink,
        spawn_refusals,
        free_slots,
        next_extra_slot,
        active_invocation_counts,
        nonconcurrent_in_flight,
        handles,
    )?;

    let task_capacity = free_task_capacity(task_limit, active_invocation_counts.len());
    if task_capacity == 0 {
        return Ok((program_outcome, Some(reloaded)));
    }

    let reloaded = match inflight.load(input) {
        Ok(reloaded) => reloaded,
        // What the programs above started is still counted. §FS-rhei-inflight-refill.4
        Err(_) if inflight.slicing => return Ok((program_outcome, None)),
        Err(err) => return Err(err),
    };
    let active_task_ids = active_invocation_counts.keys().cloned().collect::<HashSet<_>>();
    let (agent_items, agent_deferred) = collect_ready_agent_work_items(
        &reloaded,
        machines,
        settings,
        opts,
        TicketWorkSites::new(workspace_root, runtime_dir, ArtifactObservation::DISK),
        &active_task_ids,
        &stalled.union(unpromptable).cloned().collect(),
        nonconcurrent_in_flight,
        Some(sink),
    )?;
    inflight.report_deferred(false, agent_deferred, pass, sink);

    // Refills share the run's binding, including whether preload consumed it.
    // §FS-rhei-snapshot-operations.2
    let agent_outcome = schedule_agent_work_items(
        agent_items,
        task_capacity,
        unpromptable,
        tx,
        input,
        machines,
        settings,
        opts,
        live.executable_environment(),
        workspace_root,
        runtime_dir,
        run_id,
        &identity.budget,
        snapshot_override_selection,
        sink,
        spawn_refusals,
        intervene,
        free_slots,
        next_extra_slot,
        active_invocation_counts,
        nonconcurrent_in_flight,
        handles,
    )?;

    let mut skipped = program_outcome.skipped;
    skipped.extend(agent_outcome.skipped);
    let mut plan_refused = program_outcome.plan_refused;
    plan_refused.extend(agent_outcome.plan_refused);
    let outcome = ParallelScheduleOutcome {
        spawned: program_outcome.spawned + agent_outcome.spawned,
        advanced: program_outcome.advanced || agent_outcome.advanced,
        skipped,
        plan_refused,
    };
    Ok((outcome, Some(reloaded)))
}


/// One non-concurrent state of one machine source. Two tickets share a limit
/// only when both parts match: the state's name alone is not the state, since
/// a same-named state of another source is another state. The source is the
/// canonical path of the file the ticket's machine resolved from (`None` for
/// the built-in default), so two spellings of one file are one source and two
/// identical files are two. §FS-rhei-run.5.2.1
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct NonConcurrentState {
    source: Option<PathBuf>,
    state: String,
}

impl ExecutionMachines {
    /// The non-concurrent state a ticket in `state` occupies, or `None` when
    /// its own machine marks the state `concurrent`. The flag and the source
    /// both come from the ticket's own machine. §FS-rhei-run.5.2.1 §FS-rhei-states.1.2
    fn nonconcurrent_state(&self, task_id: &str, state: &str) -> Option<NonConcurrentState> {
        let concurrent = self
            .for_task_str(task_id)
            .states
            .get(state)
            .map(|def| def.concurrent)
            .unwrap_or(false);
        (!concurrent).then(|| NonConcurrentState {
            // The callback paths carry the canonical machine path each rhei
            // resolved, kept for a drifted member like its machine.
            source: self.callbacks_for_str(task_id).state_machine_path.clone(),
            state: state.to_string(),
        })
    }
}

/// One admission round's claims: the first ticket into a non-concurrent state
/// holds it for the round, and a state already in flight admits nobody.
/// Fan-out invocations of the claimant stay together. §FS-rhei-run.5.2 §FS-rhei-run.5.2.1
#[derive(Default)]
struct NonConcurrentClaims {
    in_flight: HashSet<NonConcurrentState>,
    claimant: HashMap<NonConcurrentState, String>,
}

impl NonConcurrentClaims {
    /// Claims for a refill, which also waits behind the work still running.
    fn behind(in_flight: &NonConcurrentInFlight) -> Self {
        Self { in_flight: in_flight.states(), claimant: HashMap::new() }
    }

    /// Whether `task_id` in `state` may start in this round; `false` defers it.
    fn admit(&mut self, machines: &ExecutionMachines, task_id: &str, state: &str) -> bool {
        let Some(key) = machines.nonconcurrent_state(task_id, state) else {
            return true;
        };
        if self.in_flight.contains(&key) {
            return false;
        }
        match self.claimant.get(&key) {
            Some(claimant) => claimant == task_id,
            None => {
                self.claimant.insert(key, task_id.to_string());
                true
            }
        }
    }
}

/// The non-concurrent work in flight. Each spawn is recorded under the key it
/// was admitted with, so its release frees exactly that state even if the
/// machines are re-resolved meanwhile. §FS-rhei-run.5.2.1
#[derive(Default)]
struct NonConcurrentInFlight {
    /// (ticket, state) → the key it holds and how many of its invocations run.
    held: HashMap<(String, String), (NonConcurrentState, usize)>,
}

impl NonConcurrentInFlight {
    /// Record one spawn of `task_id` in `state`, if that state is non-concurrent.
    fn hold(&mut self, machines: &ExecutionMachines, task_id: &str, state: &str) {
        if let Some(key) = machines.nonconcurrent_state(task_id, state) {
            self.held
                .entry((task_id.to_string(), state.to_string()))
                .or_insert((key, 0))
                .1 += 1;
        }
    }

    /// Release one finished spawn of `task_id` in `state`.
    fn release(&mut self, task_id: &str, state: &str) {
        let at = (task_id.to_string(), state.to_string());
        if let Some((_, count)) = self.held.get_mut(&at) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                self.held.remove(&at);
            }
        }
    }

    fn states(&self) -> HashSet<NonConcurrentState> {
        self.held.values().map(|(key, _)| key.clone()).collect()
    }
}
